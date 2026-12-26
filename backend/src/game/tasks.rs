use chrono::Utc;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};

use crate::game::{actions, armies, bots, GameEngine};
use crate::models::ServerEvent;

pub fn spawn_background_tasks(engine: Arc<RwLock<GameEngine>>, pool: SqlitePool) {
    // 1. Passive energy tick every 10 seconds
    let engine_energy = engine.clone();
    let pool_energy = pool.clone();
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(10));
        loop {
            ticker.tick().await;
            let mut pixel_counts: HashMap<String, usize> = HashMap::new();
            let mut node_bonus: HashMap<String, i32> = HashMap::new();
            let connected_ids: Vec<String>;

            {
                let eng = engine_energy.read().await;
                for cell in &eng.grid.cells {
                    if let Some(ref uid) = cell.owner_id {
                        *pixel_counts.entry(uid.clone()).or_insert(0) += 1;
                    }
                }
                for node in &eng.nodes {
                    if let Some(ref uid) = node.owner_id {
                        *node_bonus.entry(uid.clone()).or_insert(0) += node.energy_per_min;
                    }
                }
                connected_ids = eng.user_channels.keys().cloned().collect();
            }

            // 10s = 1/6 of a minute
            for uid in connected_ids {
                let (per_min, steel_pm) = {
                    let eng = engine_energy.read().await;
                    actions::compute_rates(&eng, &uid)
                };
                let delta_e = per_min / 6.0;
                let delta_s = steel_pm / 6.0;

                if let Ok(row) = sqlx::query_as::<_, (f64, f64, i64)>(
                    "UPDATE users SET energy_balance = CASE WHEN energy_balance >= 200.0 THEN energy_balance ELSE MIN(energy_balance + ?, 200.0) END, steel_balance = CASE WHEN steel_balance >= 500.0 THEN steel_balance ELSE MIN(steel_balance + ?, 500.0) END, last_energy_sync = ? WHERE id = ? RETURNING energy_balance, steel_balance, coins_balance",
                )
                .bind(delta_e)
                .bind(delta_s)
                .bind(Utc::now().to_rfc3339())
                .bind(&uid)
                .fetch_one(&pool_energy)
                .await
                {
                    let eng = engine_energy.read().await;
                    eng.send_to_user(
                        &uid,
                        ServerEvent::EnergySync {
                            energy: row.0,
                            steel: row.1,
                            coins: row.2,
                            energy_per_min: per_min,
                            steel_per_min: steel_pm,
                        },
                    );
                }
            }
        }
    });

    // 2. Canvas snapshot every 60 seconds
    let engine_snap = engine.clone();
    let pool_snap = pool.clone();
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let (season_id, width, height, blob_res) = {
                let eng = engine_snap.read().await;
                (
                    eng.season.id.clone(),
                    eng.grid.width,
                    eng.grid.height,
                    eng.grid.to_compressed_blob(),
                )
            };
            if let Ok(blob) = blob_res {
                let _ = sqlx::query(
                    "INSERT INTO canvas_snapshots (season_id, width, height, grid_blob, created_at) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(&season_id)
                .bind(width)
                .bind(height)
                .bind(&blob)
                .bind(Utc::now().to_rfc3339())
                .execute(&pool_snap)
                .await;
            }
        }
    });

    // 3. Autonomous AI bots tick every 30 seconds (0.5 min passive economy)
    let engine_bots = engine.clone();
    let pool_bots = pool.clone();
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(30));
        loop {
            ticker.tick().await;
            let mut eng = engine_bots.write().await;
            bots::step_bots(&mut eng, &pool_bots).await;
        }
    });

    // 4. Real-time armies movement & combat tick every 500ms
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_millis(500));
        loop {
            ticker.tick().await;
            let mut eng = engine.write().await;
            armies::step_armies(&mut eng, &pool).await;
        }
    });
}
