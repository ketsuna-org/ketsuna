use axum::{extract::State, http::StatusCode, Json};
use serde::Serialize;
use std::collections::HashMap;

use crate::{
    models::{BossInfo, WarLogEntry},
    AppState,
};

#[derive(Serialize)]
pub struct PlayerRank {
    pub user_id: String,
    pub username: String,
    pub color_hex: String,
    pub is_vip: bool,
    pub pixels: usize,
    pub territory_pct: f64,
}

#[derive(Serialize)]
pub struct CoalitionRank {
    pub id: String,
    pub tag: String,
    pub name: String,
    pub pixels: usize,
}

#[derive(Serialize)]
pub struct LeaderboardResponse {
    pub players: Vec<PlayerRank>,
    pub coalitions: Vec<CoalitionRank>,
    pub boss: Option<BossInfo>,
}

pub async fn get_leaderboard(
    State(state): State<AppState>,
) -> Result<Json<LeaderboardResponse>, (StatusCode, String)> {
    let (counts, total_cells, boss) = {
        let eng = state.engine.read().await;
        let mut map: HashMap<String, usize> = HashMap::new();
        for c in &eng.grid.cells {
            if let Some(ref uid) = c.owner_id {
                *map.entry(uid.clone()).or_insert(0) += 1;
            }
        }
        (map, eng.grid.cells.len().max(1), eng.current_boss.clone())
    };

    let users: Vec<(String, String, String, i32)> =
        sqlx::query_as("SELECT id, username, color_hex, is_vip FROM users")
            .fetch_all(&state.pool)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut players: Vec<PlayerRank> = users
        .into_iter()
        .filter_map(|(id, username, color_hex, is_vip)| {
            let px = *counts.get(&id).unwrap_or(&0);
            if px == 0 {
                return None;
            }
            Some(PlayerRank {
                user_id: id,
                username,
                color_hex,
                is_vip: is_vip == 1,
                pixels: px,
                territory_pct: ((px as f64 / total_cells as f64) * 10000.0).round() / 100.0,
            })
        })
        .collect();

    players.sort_by(|a, b| b.pixels.cmp(&a.pixels));
    players.truncate(20);

    let coalition_rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT id, tag, name FROM coalitions")
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();

    let members: Vec<(String, String)> =
        sqlx::query_as("SELECT coalition_id, user_id FROM coalition_members")
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();

    let mut coalitions: Vec<CoalitionRank> = coalition_rows
        .into_iter()
        .map(|(cid, tag, name)| {
            let px: usize = members
                .iter()
                .filter(|(mcid, _)| mcid == &cid)
                .map(|(_, uid)| *counts.get(uid).unwrap_or(&0))
                .sum();
            CoalitionRank {
                id: cid,
                tag,
                name,
                pixels: px,
            }
        })
        .collect();
    coalitions.sort_by(|a, b| b.pixels.cmp(&a.pixels));
    coalitions.truncate(10);

    Ok(Json(LeaderboardResponse {
        players,
        coalitions,
        boss,
    }))
}

pub async fn get_war_logs(
    State(state): State<AppState>,
) -> Result<Json<Vec<WarLogEntry>>, (StatusCode, String)> {
    let logs = sqlx::query_as::<_, WarLogEntry>(
        "SELECT id, season_id, event_type, actor_id, target_id, message, is_vip_highlight, created_at FROM war_logs ORDER BY id DESC LIMIT 40",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(logs))
}
