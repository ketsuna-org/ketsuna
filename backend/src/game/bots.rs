use chrono::Utc;
use rand::seq::SliceRandom;
use sqlx::SqlitePool;

use crate::{game::GameEngine, models::ServerEvent};

pub const BOT_FACTIONS: [(&str, &str, &str); 3] = [
    ("bot_legion_nord", "Légion Nord", "#6366f1"),
    ("bot_horde_or", "Horde d'Or", "#eab308"),
    ("bot_empire_azur", "Empire Azur", "#0ea5e9"),
];

pub async fn ensure_bots_exist(engine: &mut GameEngine, pool: &SqlitePool) {
    let now = Utc::now().to_rfc3339();
    for (id, username, color) in BOT_FACTIONS {
        let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();

        if exists.is_none() {
            let _ = sqlx::query(
                "INSERT INTO users (id, username, auth_provider, color_hex, is_guest, is_vip, coins_balance, energy_balance, steel_balance, last_energy_sync, created_at) VALUES (?, ?, 'bot', ?, 0, 0, 0, 25.0, 0.0, ?, ?)",
            )
            .bind(id)
            .bind(username)
            .bind(color)
            .bind(&now)
            .bind(&now)
            .execute(pool)
            .await;
        } else {
            let _ = sqlx::query("UPDATE users SET username = ? WHERE id = ?")
                .bind(username)
                .bind(id)
                .execute(pool)
                .await;
        }

        if engine.grid.count_user_pixels(id) == 0 {
            let (cx, cy) = engine.grid.find_free_capital_spot();
            if let Some(cell) = engine.grid.get_mut(cx, cy) {
                cell.owner_id = Some(id.to_string());
                cell.color = color.to_string();
                cell.hp = 1;
                cell.is_capital = true;
            }
            let _ = engine.tx.send(ServerEvent::CellDelta {
                x: cx,
                y: cy,
                owner_id: Some(id.to_string()),
                color: color.to_string(),
                hp: 1,
                is_bunker: false,
                is_capital: true,
                is_vip: false,
                building: None,
                building_level: 0,
                shielded: false,
            });
        }
    }
}

pub async fn step_bots(engine: &mut GameEngine, pool: &SqlitePool) {
    let total_cells = engine.grid.cells.len().max(1);
    let max_bot_cells = (total_cells / 20).min(60); // max 60 cells per bot

    for (bot_id, _username, color) in BOT_FACTIONS {
        let owned = engine.grid.count_user_pixels(bot_id);
        if owned == 0 {
            // Respawn bot if few humans are online
            if engine.user_channels.len() <= 3 {
                let (cx, cy) = engine.grid.find_free_capital_spot();
                if let Some(cell) = engine.grid.get_mut(cx, cy) {
                    cell.owner_id = Some(bot_id.to_string());
                    cell.color = color.to_string();
                    cell.hp = 1;
                    cell.is_capital = true;
                }
                let _ = engine.tx.send(ServerEvent::CellDelta {
                    x: cx,
                    y: cy,
                    owner_id: Some(bot_id.to_string()),
                    color: color.to_string(),
                    hp: 1,
                    is_bunker: false,
                    is_capital: true,
                    is_vip: false,
                    building: None,
                    building_level: 0,
                    shielded: false,
                });
            }
            continue;
        }
        let (e_pm, s_pm) = crate::game::actions::compute_rates(engine, bot_id);
        let (mut energy, mut steel): (f64, f64) = sqlx::query_as(
            "SELECT energy_balance, steel_balance FROM users WHERE id = ?",
        )
        .bind(bot_id)
        .fetch_one(pool)
        .await
        .unwrap_or((25.0, 0.0));

        // 30s tick = 0.5 min passive generation (identical to human players)
        energy = (energy + e_pm * 0.5).min(crate::game::actions::PASSIVE_ENERGY_CAP);
        steel = (steel + s_pm * 0.5).min(crate::game::actions::PASSIVE_STEEL_CAP);

        // 1. Try building if bot has >= 6 cells and enough Energy + Steel
        if owned >= 6 {
            let build_prio: [(&str, f64, f64, u8); 5] = [
                ("mine", 10.0, 20.0, 2),
                ("city", 20.0, 40.0, 3),
                ("bunker", 15.0, 20.0, 3),
                ("barracks", 15.0, 30.0, 2),
                ("dca", 20.0, 50.0, 2),
            ];
            for (b_name, e_cost, s_cost, hp) in build_prio {
                let already_has = engine.grid.cells.iter().any(|c| {
                    c.owner_id.as_deref() == Some(bot_id) && c.building.as_deref() == Some(b_name)
                });
                if already_has || energy < e_cost || steel < s_cost {
                    continue;
                }
                let mut owned_spots = Vec::new();
                for y in 0..engine.grid.height {
                    for x in 0..engine.grid.width {
                        if let Some(c) = engine.grid.get(x, y) {
                            if c.owner_id.as_deref() == Some(bot_id)
                                && !c.is_capital
                                && c.building.is_none()
                            {
                                owned_spots.push((x, y));
                            }
                        }
                    }
                }
                let spot = {
                    let mut rng = rand::thread_rng();
                    owned_spots.choose(&mut rng).copied()
                };
                if let Some((bx, by)) = spot {
                    energy -= e_cost;
                    steel -= s_cost;
                    if let Some(c) = engine.grid.get_mut(bx, by) {
                        c.building = Some(b_name.to_string());
                        c.building_level = 1;
                        c.hp = hp;
                        c.is_bunker = b_name == "bunker";
                    }
                    let _ = engine.tx.send(ServerEvent::CellDelta {
                        x: bx,
                        y: by,
                        owner_id: Some(bot_id.to_string()),
                        color: color.to_string(),
                        hp,
                        is_bunker: b_name == "bunker",
                        is_capital: false,
                        is_vip: false,
                        building: Some(b_name.to_string()),
                        building_level: 1,
                        shielded: false,
                    });
                }
                break;
            }
        }

        if owned >= max_bot_cells || energy < 5.0 {
            let _ = sqlx::query("UPDATE users SET energy_balance = ?, steel_balance = ? WHERE id = ?")
                .bind(energy)
                .bind(steel)
                .bind(bot_id)
                .execute(pool)
                .await;
            continue;
        }

        // Collect affordable neutral/unshielded adjacent candidates
        let w = engine.grid.width;
        let h = engine.grid.height;
        let mut candidates: Vec<(i32, i32, i32, f64)> = Vec::new(); // (x, y, priority, cost)

        for y in 0..h {
            for x in 0..w {
                let Some(cell) = engine.grid.get(x, y) else {
                    continue;
                };
                if cell.is_water || cell.owner_id.as_deref() == Some(bot_id) {
                    continue;
                }
                if cell.is_capital || cell.is_bunker {
                    continue;
                }
                if !engine.grid.has_adjacent_owned(x, y, bot_id) {
                    continue;
                }
                let cost = if cell.owner_id.is_none() { 5.0 } else { 10.0 };
                if energy < cost {
                    continue;
                }
                let is_node = engine.nodes.iter().any(|n| n.x == x && n.y == y);
                let prio = if is_node {
                    3
                } else if cell.owner_id.is_none() {
                    2
                } else {
                    1
                };
                candidates.push((x, y, prio, cost));
            }
        }

        if candidates.is_empty() {
            let _ = sqlx::query("UPDATE users SET energy_balance = ?, steel_balance = ? WHERE id = ?")
                .bind(energy)
                .bind(steel)
                .bind(bot_id)
                .execute(pool)
                .await;
            continue;
        }

        let max_prio = candidates.iter().map(|c| c.2).max().unwrap_or(1);
        let top: Vec<(i32, i32, f64)> = candidates
            .into_iter()
            .filter(|c| c.2 == max_prio)
            .map(|(x, y, _, cost)| (x, y, cost))
            .collect();

        let chosen = {
            let mut rng = rand::thread_rng();
            top.choose(&mut rng).copied()
        };

        if let Some((tx, ty, cost)) = chosen {
            energy -= cost;
            if let Some(cell) = engine.grid.get_mut(tx, ty) {
                cell.owner_id = Some(bot_id.to_string());
                cell.color = color.to_string();
                cell.hp = 1;
                cell.is_bunker = false;
                cell.is_capital = false;
            }
            if let Some(node) = engine.nodes.iter_mut().find(|n| n.x == tx && n.y == ty) {
                node.owner_id = Some(bot_id.to_string());
                let _ = sqlx::query("UPDATE strategic_nodes SET owner_id = ? WHERE id = ?")
                    .bind(bot_id)
                    .bind(&node.id)
                    .execute(pool)
                    .await;
            }
            let _ = engine.tx.send(ServerEvent::CellDelta {
                x: tx,
                y: ty,
                owner_id: Some(bot_id.to_string()),
                color: color.to_string(),
                hp: 1,
                is_bunker: false,
                is_capital: false,
                is_vip: false,
                building: None,
                building_level: 0,
                shielded: false,
            });
        }

        let _ = sqlx::query("UPDATE users SET energy_balance = ?, steel_balance = ? WHERE id = ?")
            .bind(energy)
            .bind(steel)
            .bind(bot_id)
            .execute(pool)
            .await;
    }
}
