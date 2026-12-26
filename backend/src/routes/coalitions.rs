use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{auth::AuthUser, models::Coalition, AppState};

#[derive(Deserialize)]
pub struct CreateCoalitionRequest {
    pub tag: String,
    pub name: String,
}

pub async fn create_coalition(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<CreateCoalitionRequest>,
) -> Result<Json<Coalition>, (StatusCode, String)> {
    let is_guest: (i32,) = sqlx::query_as("SELECT is_guest FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if is_guest.0 == 1 {
        return Err((
            StatusCode::FORBIDDEN,
            "Créez un compte (Upgrade) pour fonder une Coalition".to_string(),
        ));
    }

    let tag = payload.tag.trim().to_uppercase();
    let name = payload.name.trim();
    if tag.len() < 2 || tag.len() > 5 || name.len() < 3 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Tag (2-5 lettres) et nom (min 3 caractères) requis".to_string(),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let invite_code = format!("{}-{}", tag, &id[..4].to_uppercase());
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO coalitions (id, tag, name, owner_id, invite_code, announcement, created_at) VALUES (?, ?, ?, ?, ?, '', ?)",
    )
    .bind(&id)
    .bind(&tag)
    .bind(name)
    .bind(&auth.user_id)
    .bind(&invite_code)
    .bind(&now)
    .execute(&state.pool)
    .await
    .map_err(|_| (StatusCode::CONFLICT, "Ce tag est déjà utilisé".to_string()))?;

    sqlx::query(
        "INSERT OR REPLACE INTO coalition_members (coalition_id, user_id, role, joined_at) VALUES (?, ?, 'owner', ?)",
    )
    .bind(&id)
    .bind(&auth.user_id)
    .bind(&now)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let coalition = sqlx::query_as::<_, Coalition>("SELECT * FROM coalitions WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(coalition))
}

#[derive(Deserialize)]
pub struct JoinCoalitionRequest {
    pub invite_code: String,
}

pub async fn join_coalition(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<JoinCoalitionRequest>,
) -> Result<Json<Coalition>, (StatusCode, String)> {
    let is_guest: (i32,) = sqlx::query_as("SELECT is_guest FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if is_guest.0 == 1 {
        return Err((
            StatusCode::FORBIDDEN,
            "Créez un compte (Upgrade) pour rejoindre une Coalition".to_string(),
        ));
    }

    let coalition = sqlx::query_as::<_, Coalition>(
        "SELECT * FROM coalitions WHERE invite_code = ?",
    )
    .bind(payload.invite_code.trim())
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .ok_or((StatusCode::NOT_FOUND, "Code d'invitation invalide".to_string()))?;

    sqlx::query(
        "INSERT OR REPLACE INTO coalition_members (coalition_id, user_id, role, joined_at) VALUES (?, ?, 'member', ?)",
    )
    .bind(&coalition.id)
    .bind(&auth.user_id)
    .bind(Utc::now().to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(coalition))
}

#[derive(Serialize)]
pub struct CoalitionDetails {
    pub coalition: Option<Coalition>,
    pub member_count: i64,
}

pub async fn my_coalition(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<CoalitionDetails>, (StatusCode, String)> {
    let coalition = sqlx::query_as::<_, Coalition>(
        "SELECT c.* FROM coalitions c JOIN coalition_members m ON c.id = m.coalition_id WHERE m.user_id = ? LIMIT 1",
    )
    .bind(&auth.user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let member_count = if let Some(ref c) = coalition {
        let row: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM coalition_members WHERE coalition_id = ?")
                .bind(&c.id)
                .fetch_one(&state.pool)
                .await
                .unwrap_or((1,));
        row.0
    } else {
        0
    };

    Ok(Json(CoalitionDetails {
        coalition,
        member_count,
    }))
}

#[derive(Deserialize)]
pub struct AnnounceRequest {
    pub message: String,
}

pub async fn post_announcement(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<AnnounceRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let coalition = sqlx::query_as::<_, Coalition>(
        "SELECT c.* FROM coalitions c JOIN coalition_members m ON c.id = m.coalition_id WHERE m.user_id = ? LIMIT 1",
    )
    .bind(&auth.user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .ok_or((StatusCode::NOT_FOUND, "Aucune coalition".to_string()))?;

    sqlx::query("UPDATE coalitions SET announcement = ? WHERE id = ?")
        .bind(payload.message.trim())
        .bind(&coalition.id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let eng = state.engine.read().await;
    eng.log_war_event(
        &state.pool,
        "coalition_announce",
        Some(&auth.user_id),
        None,
        &format!("📢 [{}] {}", coalition.tag, payload.message.trim()),
        false,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
