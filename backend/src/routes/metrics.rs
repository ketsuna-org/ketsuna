use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use serde::Serialize;

use crate::AppState;

#[derive(Serialize)]
pub struct RevenueMetrics {
    pub stripe_eur: f64,
    pub ads_estimated_eur: f64,
    pub total_eur: f64,
}

#[derive(Serialize)]
pub struct CostMetrics {
    pub infra_eur: f64,
}

#[derive(Serialize)]
pub struct KpiMetrics {
    pub dau: i64,
    pub mau: i64,
    pub vip_passes_sold: i64,
    pub active_season_players: i64,
}

#[derive(Serialize)]
pub struct MoneyMakerMetrics {
    pub product: &'static str,
    pub domain: &'static str,
    pub pipeline_stage: &'static str,
    pub period: String,
    pub revenue: RevenueMetrics,
    pub costs: CostMetrics,
    pub kpis: KpiMetrics,
}

pub async fn internal_metrics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<MoneyMakerMetrics>, (StatusCode, String)> {
    let auth = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    if auth != Some(state.config.moneymaker_metrics_token.as_str()) {
        return Err((StatusCode::UNAUTHORIZED, "Invalid metrics token".to_string()));
    }

    let stripe_cents: (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM transactions WHERE status = 'completed'",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap_or((0,));

    let ads_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ad_reward_claims")
        .fetch_one(&state.pool)
        .await
        .unwrap_or((0,));

    let vip_count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM transactions WHERE status = 'completed' AND product_type = 'vip_pass'",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap_or((0,));

    let total_users: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(&state.pool)
        .await
        .unwrap_or((0,));

    let stripe_eur = ((stripe_cents.0 as f64 / 100.0) * 0.92 * 100.0).round() / 100.0;

    Ok(Json(MoneyMakerMetrics {
        product: "ketsuna",
        domain: "ketsuna.com",
        pipeline_stage: "MVP",
        period: Utc::now().format("%Y-%m").to_string(),
        revenue: RevenueMetrics {
            stripe_eur,
            ads_estimated_eur: 0.0,
            total_eur: stripe_eur,
        },
        costs: CostMetrics { infra_eur: 5.0 },
        kpis: KpiMetrics {
            dau: total_users.0,
            mau: total_users.0,
            vip_passes_sold: 0,
            active_season_players: total_users.0,
        },
    }))
}
