use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::{create_jwt, hash_password, verify_password, verify_turnstile, AuthUser},
    game::actions,
    models::User,
    AppState,
};

#[derive(Deserialize)]
pub struct GuestAuthRequest {
    pub username: String,
    pub color_hex: String,
    pub turnstile_token: Option<String>,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: User,
}

pub async fn guest_login(
    State(state): State<AppState>,
    Json(payload): Json<GuestAuthRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, String)> {
    let username = payload.username.trim();
    if username.len() < 2 || username.len() > 20 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Le pseudo doit contenir entre 2 et 20 caractères".to_string(),
        ));
    }

    let ok_turnstile = verify_turnstile(
        payload.turnstile_token.as_deref().unwrap_or(""),
        &state.config.turnstile_secret_key,
        state.config.dev_bypass_turnstile,
    )
    .await;
    if !ok_turnstile {
        return Err((
            StatusCode::FORBIDDEN,
            "Vérification anti-bot Cloudflare Turnstile échouée".to_string(),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let color = if payload.color_hex.starts_with('#') && payload.color_hex.len() == 7 {
        payload.color_hex.clone()
    } else {
        "#38bdf8".to_string()
    };

    // Ensure unique username by appending short suffix if taken
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM users WHERE username = ?")
        .bind(username)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let final_username = if exists.is_some() {
        format!("{}_{}", username, &id[..4])
    } else {
        username.to_string()
    };

    sqlx::query(
        "INSERT INTO users (id, username, auth_provider, color_hex, is_guest, is_vip, coins_balance, energy_balance, last_energy_sync, created_at) VALUES (?, ?, 'guest', ?, 1, 0, 0, 25.0, ?, ?)",
    )
    .bind(&id)
    .bind(&final_username)
    .bind(&color)
    .bind(&now)
    .bind(&now)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    {
        let mut engine = state.engine.write().await;
        let (cx, cy, shield) = actions::place_capital(&mut engine, &state.pool, &user)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        user.capital_x = Some(cx);
        user.capital_y = Some(cy);
        user.shield_until = Some(shield);
    }

    ensure_user_has_capital(&state, &mut user).await;

    let token = create_jwt(&user.id, &state.config.jwt_secret)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(AuthResponse { token, user }))
}

#[derive(Deserialize)]
pub struct UpgradeRequest {
    pub email: String,
    pub password: String,
    pub provider: Option<String>,
}

pub async fn upgrade_account(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<UpgradeRequest>,
) -> Result<Json<User>, (StatusCode, String)> {
    let email = payload.email.trim().to_lowercase();
    if !email.contains('@') || payload.password.len() < 6 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Email invalide ou mot de passe trop court (min 6 caractères)".to_string(),
        ));
    }

    let hash =
        hash_password(&payload.password).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let provider = payload.provider.unwrap_or_else(|| "email".to_string());

    sqlx::query(
        "UPDATE users SET email = ?, password_hash = ?, auth_provider = ?, is_guest = 0 WHERE id = ?",
    )
    .bind(&email)
    .bind(&hash)
    .bind(&provider)
    .bind(&auth.user_id)
    .execute(&state.pool)
    .await
    .map_err(|_| (StatusCode::CONFLICT, "Cet email est déjà utilisé".to_string()))?;

    let mut user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    ensure_user_has_capital(&state, &mut user).await;

    Ok(Json(user))
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

async fn ensure_user_has_capital(state: &AppState, user: &mut User) {
    let needs_capital = {
        let eng = state.engine.read().await;
        eng.grid.count_user_pixels(&user.id) == 0
    };
    if needs_capital {
        let mut eng = state.engine.write().await;
        if eng.grid.count_user_pixels(&user.id) == 0 {
            if let Ok((cx, cy, shield)) = actions::place_capital(&mut eng, &state.pool, user).await {
                user.capital_x = Some(cx);
                user.capital_y = Some(cy);
                user.shield_until = Some(shield);
            }
        }
    }
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, String)> {
    let email = payload.email.trim().to_lowercase();
    let mut user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or((StatusCode::UNAUTHORIZED, "Identifiants invalides".to_string()))?;

    let hash = user
        .password_hash
        .as_deref()
        .ok_or((StatusCode::UNAUTHORIZED, "Identifiants invalides".to_string()))?;

    if !verify_password(&payload.password, hash) {
        return Err((StatusCode::UNAUTHORIZED, "Identifiants invalides".to_string()));
    }

    ensure_user_has_capital(&state, &mut user).await;

    let token = create_jwt(&user.id, &state.config.jwt_secret)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(AuthResponse { token, user }))
}

pub async fn me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<User>, (StatusCode, String)> {
    let mut user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or((StatusCode::NOT_FOUND, "Utilisateur introuvable".to_string()))?;

    // Offline energy catch-up (capped at 8 hours = 480 min)
    if let Ok(last_dt) = chrono::DateTime::parse_from_rfc3339(&user.last_energy_sync) {
        let elapsed_mins = ((Utc::now() - last_dt.with_timezone(&Utc)).num_seconds() as f64 / 60.0)
            .clamp(0.0, 480.0);
        if elapsed_mins >= 0.5 {
            let per_min = {
                let eng = state.engine.read().await;
                crate::game::actions::compute_energy_per_min(&eng, &user.id, user.is_vip)
            };
            let gained = per_min * elapsed_mins;
            let new_energy = if user.energy_balance >= crate::game::actions::PASSIVE_ENERGY_CAP {
                user.energy_balance
            } else {
                (user.energy_balance + gained).min(crate::game::actions::PASSIVE_ENERGY_CAP)
            };
            let now = Utc::now().to_rfc3339();
            let _ = sqlx::query(
                "UPDATE users SET energy_balance = ?, last_energy_sync = ? WHERE id = ?",
            )
            .bind(new_energy)
            .bind(&now)
            .bind(&user.id)
            .execute(&state.pool)
            .await;
            user.energy_balance = new_energy;
            user.last_energy_sync = now;
        }
    }

    ensure_user_has_capital(&state, &mut user).await;

    Ok(Json(user))
}
