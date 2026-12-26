mod auth;
mod config;
mod db;
mod game;
mod models;
mod routes;

use axum::{
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};
use tracing_subscriber::EnvFilter;

use crate::{config::Config, game::GameEngine};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub engine: Arc<RwLock<GameEngine>>,
    pub config: Config,
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok", "service": "ketsuna-backend" }))
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/guest", post(routes::auth::guest_login))
        .route("/api/auth/upgrade", post(routes::auth::upgrade_account))
        .route("/api/auth/login", post(routes::auth::login))
        .route("/api/auth/me", get(routes::auth::me))
        .route("/api/season/current", get(routes::season::current_season))
        .route("/api/season/canvas", get(routes::season::get_canvas))
        .route("/api/season/hall-of-fame", get(routes::season::hall_of_fame))
        .route(
            "/api/season/{id}/snapshots",
            get(routes::season::season_snapshots),
        )
        .route("/api/billing/checkout", post(routes::billing::create_checkout))
        .route("/api/billing/webhook", post(routes::billing::stripe_webhook))
        .route("/api/billing/buy-energy", post(routes::billing::buy_energy_with_coins))
        .route("/api/billing/reset-cooldown", post(routes::billing::reset_cooldown))
        .route("/api/billing/broadcast", post(routes::billing::send_broadcast))
        .route("/api/leaderboard", get(routes::leaderboard::get_leaderboard))
        .route("/api/war-logs", get(routes::leaderboard::get_war_logs))
        .route("/api/coalitions", post(routes::coalitions::create_coalition))
        .route("/api/coalitions/join", post(routes::coalitions::join_coalition))
        .route("/api/coalitions/me", get(routes::coalitions::my_coalition))
        .route(
            "/api/coalitions/announce",
            post(routes::coalitions::post_announcement),
        )
        .route("/api/internal/metrics", get(routes::metrics::internal_metrics))
        .route("/ws", get(routes::ws::ws_handler))
        .fallback_service(
            ServeDir::new(&state.config.static_dir)
                .fallback(ServeFile::new(format!("{}/index.html", state.config.static_dir))),
        )
        .layer(CorsLayer::permissive())
        .with_state(state)
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env();
    let pool = db::init_pool(&config.database_url)
        .await
        .expect("Failed to initialize SQLite database");

    let engine = GameEngine::init(&pool, config.season_duration_days)
        .await
        .expect("Failed to initialize GameEngine");
    let engine = Arc::new(RwLock::new(engine));

    game::tasks::spawn_background_tasks(engine.clone(), pool.clone());

    let state = AppState {
        pool,
        engine,
        config: config.clone(),
    };

    let app = build_router(state);
    let addr = format!("0.0.0.0:{}", config.port);
    tracing::info!("🚀 Ketsuna backend listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind port");
    axum::serve(listener, app).await.expect("Server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{actions, boss, grid::Grid};
    use chrono::Utc;

    #[test]
    fn test_grid_expansion_and_adjacency() {
        let mut grid = Grid::new(100, 100);
        assert_eq!(grid.next_tier(), Some((150, 150)));
        if let Some(c) = grid.get_mut(10, 10) {
            c.owner_id = Some("u1".to_string());
            c.color = "#ff0000".to_string();
        }
        assert!(grid.has_adjacent_owned(11, 10, "u1"));
        assert!(!grid.has_adjacent_owned(12, 10, "u1"));

        grid.expand(150, 150);
        assert_eq!(grid.width, 150);
        assert_eq!(grid.get(10, 10).unwrap().owner_id.as_deref(), Some("u1"));
    }

    #[test]
    fn test_boss_detection_over_15_percent() {
        let mut grid = Grid::new(10, 10); // 100 cells
        for i in 0..16 {
            let x = i % 10;
            let y = i / 10;
            grid.get_mut(x, y).unwrap().owner_id = Some("boss1".to_string());
        }
        let b = boss::compute_boss(&grid).expect("Should detect boss >= 15%");
        assert_eq!(b.user_id, "boss1");
        assert!(b.territory_pct >= 15.0);
    }

    #[tokio::test]
    async fn test_game_actions_and_bunker_hp() {
        let pool = db::init_pool("sqlite::memory:").await.unwrap();
        let mut eng = GameEngine::init(&pool, 14).await.unwrap();
        let now = Utc::now().to_rfc3339();

        for (uid, uname, color) in [("u1", "Alpha", "#ff0000"), ("u2", "Bravo", "#00ff00")] {
            sqlx::query(
                "INSERT INTO users (id, username, auth_provider, color_hex, is_guest, is_vip, coins_balance, energy_balance, last_energy_sync, created_at) VALUES (?, ?, 'guest', ?, 1, 0, 50, 50.0, ?, ?)",
            )
            .bind(uid)
            .bind(uname)
            .bind(color)
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await
            .unwrap();
        }

        // u1 owns (5,5) and builds bunker
        eng.grid = crate::game::grid::Grid::new(100, 100);
        eng.grid.get_mut(5, 5).unwrap().owner_id = Some("u1".to_string());
        actions::build_bunker(&mut eng, &pool, "u1", 5, 5).await.unwrap();
        assert_eq!(eng.grid.get(5, 5).unwrap().hp, 3);

        // u2 owns (6,5) and attacks bunker (5,5) -> hp 3 -> 2
        eng.grid.get_mut(6, 5).unwrap().owner_id = Some("u2".to_string());
        actions::place_pixel(&mut eng, &pool, "u2", 5, 5, None).await.unwrap();
        assert_eq!(eng.grid.get(5, 5).unwrap().hp, 2);
        assert_eq!(eng.grid.get(5, 5).unwrap().owner_id.as_deref(), Some("u1"));
    }

    #[tokio::test]
    async fn test_flank_cost_and_encirclement() {
        let pool = db::init_pool("sqlite::memory:").await.unwrap();
        let mut eng = GameEngine::init(&pool, 14).await.unwrap();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            "INSERT INTO users (id, username, auth_provider, color_hex, is_guest, is_vip, coins_balance, energy_balance, last_energy_sync, created_at) VALUES ('u1', 'Alpha', 'guest', '#ff0000', 1, 0, 50, 50.0, ?, ?)",
        )
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();

        // Surround (10, 10) on 3 sides: (9,10), (11,10), (10,9)
        eng.grid = crate::game::grid::Grid::new(100, 100);
        for (x, y) in [(9, 10), (11, 10), (10, 9)] {
            eng.grid.get_mut(x, y).unwrap().owner_id = Some("u1".to_string());
        }
        // Place enemy at (10, 10) -> flank bonus (>=2 allies) => costs 5 energy instead of 10
        eng.grid.get_mut(10, 10).unwrap().owner_id = Some("enemy".to_string());
        actions::place_pixel(&mut eng, &pool, "u1", 10, 10, None).await.unwrap();
        let u1_energy: f64 = sqlx::query_scalar("SELECT energy_balance FROM users WHERE id = 'u1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!((u1_energy - 45.0).abs() < 0.01);

        // Surround a neutral cell at (20, 20) -> should NOT be captured for free
        for (x, y) in [(19, 20), (21, 20), (20, 19)] {
            eng.grid.get_mut(x, y).unwrap().owner_id = Some("u1".to_string());
        }
        eng.grid.get_mut(19, 21).unwrap().owner_id = Some("u1".to_string());
        actions::place_pixel(&mut eng, &pool, "u1", 20, 21, None).await.unwrap();
        assert_eq!(eng.grid.get(20, 20).unwrap().owner_id, None);

        // Surround an enemy cell at (25, 25) -> SHOULD be captured by encirclement
        for (x, y) in [(24, 25), (26, 25), (25, 24)] {
            eng.grid.get_mut(x, y).unwrap().owner_id = Some("u1".to_string());
        }
        eng.grid.get_mut(25, 25).unwrap().owner_id = Some("enemy".to_string());
        eng.grid.get_mut(24, 26).unwrap().owner_id = Some("u1".to_string());
        actions::place_pixel(&mut eng, &pool, "u1", 25, 26, None).await.unwrap();
        assert_eq!(eng.grid.get(25, 25).unwrap().owner_id.as_deref(), Some("u1"));
    }

    #[tokio::test]
    async fn test_capital_capture_annexes_empire() {
        let pool = db::init_pool("sqlite::memory:").await.unwrap();
        let mut eng = GameEngine::init(&pool, 14).await.unwrap();
        let now = Utc::now().to_rfc3339();

        for (uid, uname, color) in [("u1", "Alpha", "#ff0000"), ("u2", "Victim", "#00ff00")] {
            sqlx::query(
                "INSERT INTO users (id, username, auth_provider, color_hex, is_guest, is_vip, coins_balance, energy_balance, last_energy_sync, created_at) VALUES (?, ?, 'guest', ?, 1, 0, 50, 50.0, ?, ?)",
            )
            .bind(uid)
            .bind(uname)
            .bind(color)
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await
            .unwrap();
        }

        eng.grid = crate::game::grid::Grid::new(100, 100);
        eng.grid.get_mut(10, 10).unwrap().owner_id = Some("u1".to_string());
        // Victim has capital at (11,10) and another cell at (30,30)
        {
            let c = eng.grid.get_mut(11, 10).unwrap();
            c.owner_id = Some("u2".to_string());
            c.is_capital = true;
        }
        eng.grid.get_mut(30, 30).unwrap().owner_id = Some("u2".to_string());

        actions::place_pixel(&mut eng, &pool, "u1", 11, 10, None).await.unwrap();
        // (30, 30) should now belong to u1!
        assert_eq!(eng.grid.get(30, 30).unwrap().owner_id.as_deref(), Some("u1"));
    }
}
