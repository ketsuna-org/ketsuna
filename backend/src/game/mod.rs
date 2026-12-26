pub mod actions;
pub mod armies;
pub mod boss;
pub mod bots;
pub mod grid;
pub mod tasks;
pub mod world_map;

use chrono::{Duration, Utc};
use rand::Rng;
use sqlx::SqlitePool;
use std::collections::HashMap;
use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;

use crate::{
    game::grid::Grid,
    models::{Army, BossInfo, Season, ServerEvent, StrategicNode},
};

pub struct GameEngine {
    pub season: Season,
    pub grid: Grid,
    pub nodes: Vec<StrategicNode>,
    pub armies: Vec<Army>,
    pub current_boss: Option<BossInfo>,
    pub tx: broadcast::Sender<ServerEvent>,
    pub user_channels: HashMap<String, mpsc::UnboundedSender<ServerEvent>>,
}

impl GameEngine {
    pub async fn init(pool: &SqlitePool, season_duration_days: i64) -> Result<Self, sqlx::Error> {
        let (tx, _) = broadcast::channel(4096);

        let existing_season = sqlx::query_as::<_, Season>(
            "SELECT id, name, width, height, starts_at, ends_at, status, timelapse_url FROM seasons WHERE status = 'active' ORDER BY starts_at DESC LIMIT 1",
        )
        .fetch_optional(pool)
        .await?;

        let existing_season = match existing_season {
            Some(s) if !world_map::is_world_map_size(s.width, s.height) => {
                sqlx::query("UPDATE seasons SET status = 'archived' WHERE id = ?")
                    .bind(&s.id)
                    .execute(pool)
                    .await?;
                sqlx::query("UPDATE users SET capital_x = NULL, capital_y = NULL")
                    .execute(pool)
                    .await?;
                None
            }
            other => other,
        };

        let season = match existing_season {
            Some(s) => s,
            None => {
                let now = Utc::now();
                let ends = now + Duration::days(season_duration_days);
                let s = Season {
                    id: Uuid::new_v4().to_string(),
                    name: format!("Saison 1 — Carte du Monde ({})", now.format("%b %Y")),
                    width: world_map::WORLD_WIDTH,
                    height: world_map::WORLD_HEIGHT,
                    starts_at: now.to_rfc3339(),
                    ends_at: ends.to_rfc3339(),
                    status: "active".to_string(),
                    timelapse_url: None,
                };
                sqlx::query(
                    "INSERT INTO seasons (id, name, width, height, starts_at, ends_at, status) VALUES (?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&s.id)
                .bind(&s.name)
                .bind(s.width)
                .bind(s.height)
                .bind(&s.starts_at)
                .bind(&s.ends_at)
                .bind(&s.status)
                .execute(pool)
                .await?;
                s
            }
        };

        // Restore latest snapshot if any
        let snapshot: Option<(Vec<u8>,)> = sqlx::query_as(
            "SELECT grid_blob FROM canvas_snapshots WHERE season_id = ? ORDER BY id DESC LIMIT 1",
        )
        .bind(&season.id)
        .fetch_optional(pool)
        .await?;

        let grid = match snapshot {
            Some((blob,)) => {
                Grid::from_compressed_blob(&blob).unwrap_or_else(|_| Grid::new_world_map())
            }
            None => Grid::new_world_map(),
        };

        let mut nodes = sqlx::query_as::<_, StrategicNode>(
            "SELECT id, season_id, x, y, node_type, energy_per_min, owner_id FROM strategic_nodes WHERE season_id = ?",
        )
        .bind(&season.id)
        .fetch_all(pool)
        .await?;

        if nodes.is_empty() {
            nodes = Self::spawn_nodes(pool, &season.id, &grid, 0, 0, grid.width, grid.height, 24).await?;
        }

        let mut engine = Self {
            season,
            grid,
            nodes,
            armies: Vec::new(),
            current_boss: None,
            tx,
            user_channels: HashMap::new(),
        };

        bots::ensure_bots_exist(&mut engine, pool).await;
        engine.refresh_boss(pool).await;
        Ok(engine)
    }

    pub async fn spawn_nodes(
        pool: &SqlitePool,
        season_id: &str,
        grid: &Grid,
        min_x: i32,
        min_y: i32,
        max_x: i32,
        max_y: i32,
        count: usize,
    ) -> Result<Vec<StrategicNode>, sqlx::Error> {
        let mut spawned = Vec::with_capacity(count);
        let mut coords = Vec::with_capacity(count);
        {
            let mut rng = rand::thread_rng();
            let mut attempts = 0;
            while coords.len() < count && attempts < count * 40 {
                attempts += 1;
                let x = rng.gen_range((min_x + 2)..(max_x - 2).max(min_x + 3));
                let y = rng.gen_range((min_y + 2)..(max_y - 2).max(min_y + 3));
                if grid.get(x, y).map(|c| !c.is_water).unwrap_or(false) && !coords.contains(&(x, y))
                {
                    coords.push((x, y));
                }
            }
        }
        for (i, (x, y)) in coords.into_iter().enumerate() {
            let node_type = if i % 2 == 0 { "city" } else { "mine" };
            let node = StrategicNode {
                id: Uuid::new_v4().to_string(),
                season_id: season_id.to_string(),
                x,
                y,
                node_type: node_type.to_string(),
                energy_per_min: 2,
                owner_id: None,
            };
            sqlx::query(
                "INSERT INTO strategic_nodes (id, season_id, x, y, node_type, energy_per_min, owner_id) VALUES (?, ?, ?, ?, ?, ?, NULL)",
            )
            .bind(&node.id)
            .bind(&node.season_id)
            .bind(node.x)
            .bind(node.y)
            .bind(&node.node_type)
            .bind(node.energy_per_min)
            .execute(pool)
            .await?;
            spawned.push(node);
        }
        Ok(spawned)
    }

    pub fn send_to_user(&self, user_id: &str, event: ServerEvent) {
        if let Some(ch) = self.user_channels.get(user_id) {
            let _ = ch.send(event);
        }
    }

    pub async fn log_war_event(
        &self,
        pool: &SqlitePool,
        event_type: &str,
        actor_id: Option<&str>,
        target_id: Option<&str>,
        message: &str,
        is_vip_highlight: bool,
    ) {
        let now = Utc::now().to_rfc3339();
        let vip_int = if is_vip_highlight { 1 } else { 0 };
        let res = sqlx::query(
            "INSERT INTO war_logs (season_id, event_type, actor_id, target_id, message, is_vip_highlight, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&self.season.id)
        .bind(event_type)
        .bind(actor_id)
        .bind(target_id)
        .bind(message)
        .bind(vip_int)
        .bind(&now)
        .execute(pool)
        .await;

        let id = res.map(|r| r.last_insert_rowid()).unwrap_or(0);
        let _ = self.tx.send(ServerEvent::WarLog {
            id,
            event_type: event_type.to_string(),
            message: message.to_string(),
            is_vip_highlight,
            timestamp: now,
        });
    }

    pub async fn refresh_boss(&mut self, pool: &SqlitePool) {
        let candidate = boss::compute_boss(&self.grid);
        match candidate {
            Some(c) => {
                let already_same = self
                    .current_boss
                    .as_ref()
                    .map(|b| b.user_id == c.user_id)
                    .unwrap_or(false);

                let user_row: Option<(String, String)> =
                    sqlx::query_as("SELECT username, color_hex FROM users WHERE id = ?")
                        .bind(&c.user_id)
                        .fetch_optional(pool)
                        .await
                        .ok()
                        .flatten();

                if let Some((username, color_hex)) = user_row {
                    let info = BossInfo {
                        user_id: c.user_id.clone(),
                        username: username.clone(),
                        color_hex,
                        territory_pct: c.territory_pct,
                        bounty_reward: "+3 EN & +1 CR / PIXEL REPRIS".to_string(),
                    };
                    if !already_same {
                        let _ = self.tx.send(ServerEvent::BossBounty {
                            user_id: info.user_id.clone(),
                            username: info.username.clone(),
                            territory_pct: info.territory_pct,
                            bounty_reward: info.bounty_reward.clone(),
                        });
                        self.log_war_event(
                            pool,
                            "boss_crowned",
                            Some(&info.user_id),
                            None,
                            &format!(
                                "[BOSS] {} controle {:.1}% de la carte ! Prime active.",
                                info.username, info.territory_pct
                            ),
                            false,
                        )
                        .await;
                    }
                    self.current_boss = Some(info);
                }
            }
            None => {
                self.current_boss = None;
            }
        }
    }

    pub async fn check_and_expand(&mut self, pool: &SqlitePool) {
        if self.grid.occupancy_ratio() > self.grid.expansion_threshold() {
            if let Some((nw, nh)) = self.grid.next_tier() {
                let old_w = self.grid.width;
                let old_h = self.grid.height;

                if world_map::is_world_map_size(nw, nh) {
                    self.grid.expand_world_map(nw, nh);

                    let _ = sqlx::query(
                        "UPDATE users SET capital_x = (capital_x * ?) / ?, capital_y = (capital_y * ?) / ? WHERE capital_x IS NOT NULL AND capital_y IS NOT NULL",
                    )
                    .bind(nw)
                    .bind(old_w)
                    .bind(nh)
                    .bind(old_h)
                    .execute(pool)
                    .await;

                    let _ = sqlx::query(
                        "UPDATE strategic_nodes SET x = (x * ?) / ?, y = (y * ?) / ? WHERE season_id = ?",
                    )
                    .bind(nw)
                    .bind(old_w)
                    .bind(nh)
                    .bind(old_h)
                    .bind(&self.season.id)
                    .execute(pool)
                    .await;

                    for node in &mut self.nodes {
                        node.x = (node.x * nw) / old_w;
                        node.y = (node.y * nh) / old_h;
                    }

                    let _ = sqlx::query(
                        "UPDATE golden_pixels SET x = (x * ?) / ?, y = (y * ?) / ? WHERE season_id = ?",
                    )
                    .bind(nw)
                    .bind(old_w)
                    .bind(nh)
                    .bind(old_h)
                    .bind(&self.season.id)
                    .execute(pool)
                    .await;

                    for army in &mut self.armies {
                        army.x = (army.x * nw) / old_w;
                        army.y = (army.y * nh) / old_h;
                        if let (Some(tx), Some(ty)) = (army.target_x, army.target_y) {
                            army.target_x = Some((tx * nw) / old_w);
                            army.target_y = Some((ty * nh) / old_h);
                        }
                    }

                    if let Ok(extra) =
                        Self::spawn_nodes(pool, &self.season.id, &self.grid, 0, 0, nw, nh, 12).await
                    {
                        self.nodes.extend(extra);
                    }
                } else {
                    self.grid.expand(nw, nh);
                    if let Ok(extra) =
                        Self::spawn_nodes(pool, &self.season.id, &self.grid, old_w, 0, nw, nh, 8)
                            .await
                    {
                        self.nodes.extend(extra);
                    }
                }

                self.season.width = nw;
                self.season.height = nh;
                let _ = sqlx::query("UPDATE seasons SET width = ?, height = ? WHERE id = ?")
                    .bind(nw)
                    .bind(nh)
                    .bind(&self.season.id)
                    .execute(pool)
                    .await;

                if let Ok(blob) = self.grid.to_compressed_blob() {
                    let _ = sqlx::query(
                        "INSERT INTO canvas_snapshots (season_id, width, height, grid_blob, created_at) VALUES (?, ?, ?, ?, ?)",
                    )
                    .bind(&self.season.id)
                    .bind(nw)
                    .bind(nh)
                    .bind(&blob)
                    .bind(Utc::now().to_rfc3339())
                    .execute(pool)
                    .await;
                }

                let _ = self.tx.send(ServerEvent::CanvasExpanded {
                    new_width: nw,
                    new_height: nh,
                });
                self.log_war_event(
                    pool,
                    "canvas_expanded",
                    None,
                    None,
                    &format!("[CARTE] Carte du Monde agrandie a {}x{} !", nw, nh),
                    false,
                )
                .await;
            }
        }
    }
}
