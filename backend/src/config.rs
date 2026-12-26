use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    pub dev_bypass_turnstile: bool,
    pub turnstile_secret_key: String,
    pub stripe_secret_key: String,
    pub stripe_webhook_secret: String,
    pub public_url: String,
    pub moneymaker_metrics_token: String,
    pub season_duration_days: i64,
    pub static_dir: String,
    pub allow_simulated_payments: bool,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite:ketsuna.db?mode=rwc".to_string()),
            jwt_secret: env::var("JWT_SECRET")
                .unwrap_or_else(|_| "ketsuna-dev-secret-change-me-in-production".to_string()),
            dev_bypass_turnstile: env::var("DEV_BYPASS_TURNSTILE")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(true),
            turnstile_secret_key: env::var("TURNSTILE_SECRET_KEY").unwrap_or_default(),
            stripe_secret_key: env::var("STRIPE_SECRET_KEY").unwrap_or_default(),
            stripe_webhook_secret: env::var("STRIPE_WEBHOOK_SECRET").unwrap_or_default(),
            public_url: env::var("PUBLIC_URL")
                .unwrap_or_else(|_| "http://localhost:8080".to_string()),
            moneymaker_metrics_token: env::var("MONEYMAKER_METRICS_TOKEN")
                .unwrap_or_else(|_| "ketsuna-metrics-dev-token".to_string()),
            season_duration_days: env::var("SEASON_DURATION_DAYS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(14),
            static_dir: env::var("STATIC_DIR").unwrap_or_else(|_| "../frontend/dist".to_string()),
            allow_simulated_payments: env::var("ALLOW_SIMULATED_PAYMENTS")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false),
        }
    }
}
