use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Serialize;
use std::collections::HashMap;

use crate::{
    game::grid::{Cell, Grid},
    models::{Army, BossInfo, GoldenPixel, SeaLane, Season, StrategicNode},
    AppState,
};

pub async fn current_season(State(state): State<AppState>) -> Json<Season> {
    let eng = state.engine.read().await;
    Json(eng.season.clone())
}

#[derive(Serialize)]
pub struct OwnerMeta {
    pub username: String,
    pub color_hex: String,
    pub is_bot: bool,
}

#[derive(Serialize)]
pub struct CanvasPayload {
    pub season: Season,
    pub width: i32,
    pub height: i32,
    pub cells: Vec<Cell>,
    pub nodes: Vec<StrategicNode>,
    pub armies: Vec<Army>,
    pub golden_pixels: Vec<GoldenPixel>,
    pub boss: Option<BossInfo>,
    pub owners: HashMap<String, OwnerMeta>,
    pub sea_lanes: Vec<SeaLane>,
}

pub async fn get_canvas(
    State(state): State<AppState>,
) -> Result<Json<CanvasPayload>, (StatusCode, String)> {
    let eng = state.engine.read().await;
    let golden_pixels = sqlx::query_as::<_, GoldenPixel>(
        "SELECT season_id, x, y, owner_id, message, link_url, created_at FROM golden_pixels WHERE season_id = ?",
    )
    .bind(&eng.season.id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let user_rows: Vec<(String, String, String, String)> =
        sqlx::query_as("SELECT id, username, color_hex, auth_provider FROM users")
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();

    let mut owners = HashMap::new();
    for (id, username, color_hex, auth_provider) in user_rows {
        owners.insert(
            id,
            OwnerMeta {
                username,
                color_hex,
                is_bot: auth_provider == "bot",
            },
        );
    }

    Ok(Json(CanvasPayload {
        season: eng.season.clone(),
        width: eng.grid.width,
        height: eng.grid.height,
        cells: eng.grid.cells.clone(),
        nodes: eng.nodes.clone(),
        armies: eng.armies.clone(),
        golden_pixels,
        boss: eng.current_boss.clone(),
        owners,
        sea_lanes: crate::game::world_map::compute_sea_lanes(&eng.grid),
    }))
}

pub async fn hall_of_fame(
    State(state): State<AppState>,
) -> Result<Json<Vec<Season>>, (StatusCode, String)> {
    let seasons = sqlx::query_as::<_, Season>(
        "SELECT id, name, width, height, starts_at, ends_at, status, timelapse_url FROM seasons ORDER BY starts_at DESC LIMIT 20",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(seasons))
}

#[derive(Serialize)]
pub struct SnapshotFrame {
    pub width: i32,
    pub height: i32,
    pub colors: Vec<String>,
    pub created_at: String,
}

pub async fn season_snapshots(
    State(state): State<AppState>,
    Path(season_id): Path<String>,
) -> Result<Json<Vec<SnapshotFrame>>, (StatusCode, String)> {
    let rows: Vec<(i32, i32, Vec<u8>, String)> = sqlx::query_as(
        "SELECT width, height, grid_blob, created_at FROM canvas_snapshots WHERE season_id = ? ORDER BY id ASC LIMIT 60",
    )
    .bind(&season_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut frames = Vec::new();
    for (w, h, blob, created_at) in rows {
        if let Ok(grid) = Grid::from_compressed_blob(&blob) {
            frames.push(SnapshotFrame {
                width: w,
                height: h,
                colors: grid.cells.into_iter().map(|c| c.color).collect(),
                created_at,
            });
        }
    }

    Ok(Json(frames))
}
