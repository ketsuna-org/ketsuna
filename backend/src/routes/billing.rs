use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    models::{ServerEvent, User},
    AppState,
};

#[derive(Deserialize)]
pub struct CheckoutRequest {
    pub product_type: String, // "pack_recrue" | "pack_commandant" | "pack_empereur" | "vip_pass"
}

#[derive(Serialize)]
pub struct CheckoutResponse {
    pub checkout_url: String,
    pub simulated: bool,
}

fn product_details(product_type: &str) -> Option<(i64, i64, f64, &'static str)> {
    match product_type {
        "pack_recrue" => Some((199, 200, 0.0, "Pack Recrue — 200 Ketsuna Coins")),
        "pack_commandant" => Some((499, 600, 0.0, "Pack Commandant — 600 Ketsuna Coins")),
        "pack_empereur" => Some((1499, 2000, 0.0, "Pack Empereur — 2 000 Ketsuna Coins")),
        "energy_assaut" => Some((199, 0, 150.0, "Pack Assaut — +150 Énergie")),
        "energy_blitz" => Some((499, 0, 500.0, "Pack Blitzkrieg — +500 Énergie")),
        "energy_domination" => Some((1499, 0, 2000.0, "Pack Domination — +2 000 Énergie")),
        _ => None,
    }
}

fn payment_link_url(product_type: &str) -> Option<&'static str> {
    match product_type {
        "pack_recrue" => Some("https://buy.stripe.com/dRm4gzbJSa1aggS4jE9sk01"),
        "pack_commandant" => Some("https://buy.stripe.com/00w5kD01a2yId4G9DY9sk02"),
        "pack_empereur" => Some("https://buy.stripe.com/bJe28r5lu3CM9Su7vQ9sk03"),
        "energy_assaut" => Some("https://buy.stripe.com/3cIcN529ia1a1lY4jE9sk04"),
        "energy_blitz" => Some("https://buy.stripe.com/8x2cN5cNW4GQ7KmaI29sk05"),
        "energy_domination" => Some("https://buy.stripe.com/5kQfZh8xGgpyd4G3fA9sk06"),
        _ => None,
    }
}

pub async fn create_checkout(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<CheckoutRequest>,
) -> Result<Json<CheckoutResponse>, (StatusCode, String)> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let (amount_cents, _coins, _energy, label) = product_details(&payload.product_type)
        .ok_or((StatusCode::BAD_REQUEST, "Produit inconnu".to_string()))?;

    let tx_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    // Local dev simulation when explicitly enabled
    if state.config.allow_simulated_payments && state.config.stripe_secret_key.is_empty() {
        let session_id = format!("sim_{}", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO transactions (id, user_id, stripe_session_id, product_type, amount_cents, currency, status, created_at) VALUES (?, ?, ?, ?, ?, 'usd', 'pending', ?)",
        )
        .bind(&tx_id)
        .bind(&user.id)
        .bind(&session_id)
        .bind(&payload.product_type)
        .bind(amount_cents)
        .bind(&now)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        fulfill_transaction(&state, &session_id).await?;

        return Ok(Json(CheckoutResponse {
            checkout_url: format!("{}/?checkout=success&sim=1", state.config.public_url),
            simulated: true,
        }));
    }

    // Stripe Payment Links (supports Card, Stripe Link, Apple Pay, Google Pay automatically)
    if let Some(base_link) = payment_link_url(&payload.product_type) {
        let mut url = reqwest::Url::parse(base_link)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("client_reference_id", &user.id);
            if let Some(ref email) = user.email {
                if !email.is_empty() {
                    pairs.append_pair("prefilled_email", email);
                }
            }
        }
        return Ok(Json(CheckoutResponse {
            checkout_url: url.to_string(),
            simulated: false,
        }));
    }

    // Fallback: if no Stripe key configured and no Payment Link matched
    if state.config.stripe_secret_key.is_empty() {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "Paiements Stripe non configurés".to_string(),
        ));
    }

    // Real Stripe Checkout Session via REST API
    let client = reqwest::Client::new();
    let success_url = format!("{}/?checkout=success", state.config.public_url);
    let cancel_url = format!("{}/?checkout=cancel", state.config.public_url);

    let res = client
        .post("https://api.stripe.com/v1/checkout/sessions")
        .bearer_auth(&state.config.stripe_secret_key)
        .form(&[
            ("mode", "payment"),
            ("success_url", &success_url),
            ("cancel_url", &cancel_url),
            ("line_items[0][price_data][currency]", "usd"),
            (
                "line_items[0][price_data][unit_amount]",
                &amount_cents.to_string(),
            ),
            ("line_items[0][price_data][product_data][name]", label),
            ("line_items[0][quantity]", "1"),
            ("metadata[user_id]", &user.id),
            ("metadata[product_type]", &payload.product_type),
        ])
        .send()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;

    let json: serde_json::Value = res
        .json()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;

    let session_id = json["id"]
        .as_str()
        .ok_or((StatusCode::BAD_GATEWAY, "Erreur Stripe Checkout".to_string()))?
        .to_string();
    let checkout_url = json["url"]
        .as_str()
        .ok_or((StatusCode::BAD_GATEWAY, "URL Stripe manquante".to_string()))?
        .to_string();

    sqlx::query(
        "INSERT INTO transactions (id, user_id, stripe_session_id, product_type, amount_cents, currency, status, created_at) VALUES (?, ?, ?, ?, ?, 'usd', 'pending', ?)",
    )
    .bind(&tx_id)
    .bind(&user.id)
    .bind(&session_id)
    .bind(&payload.product_type)
    .bind(amount_cents)
    .bind(&now)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(CheckoutResponse {
        checkout_url,
        simulated: false,
    }))
}

pub async fn stripe_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, (StatusCode, String)> {
    if !state.config.stripe_webhook_secret.is_empty() {
        let sig_header = headers
            .get("stripe-signature")
            .and_then(|v| v.to_str().ok())
            .ok_or((StatusCode::BAD_REQUEST, "Missing Stripe-Signature".to_string()))?;

        let mut timestamp = "";
        let mut v1_sig = "";
        for part in sig_header.split(',') {
            if let Some(t) = part.strip_prefix("t=") {
                timestamp = t;
            } else if let Some(v) = part.strip_prefix("v1=") {
                v1_sig = v;
            }
        }

        let signed_payload = format!("{}.{}", timestamp, String::from_utf8_lossy(&body));
        let mut mac =
            Hmac::<Sha256>::new_from_slice(state.config.stripe_webhook_secret.as_bytes())
                .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "HMAC error".to_string()))?;
        mac.update(signed_payload.as_bytes());
        let expected = hex::encode(mac.finalize().into_bytes());
        if expected != v1_sig {
            return Err((StatusCode::BAD_REQUEST, "Signature Stripe invalide".to_string()));
        }
    }

    let event: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| (StatusCode::BAD_REQUEST, "JSON invalide".to_string()))?;

    if event["type"].as_str() == Some("checkout.session.completed") {
        let session = &event["data"]["object"];
        if let Some(session_id) = session["id"].as_str() {
            let exists: Option<(String,)> = sqlx::query_as(
                "SELECT id FROM transactions WHERE stripe_session_id = ?",
            )
            .bind(session_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

            if exists.is_none() {
                let user_id = session["client_reference_id"]
                    .as_str()
                    .or_else(|| session["metadata"]["user_id"].as_str());
                let product_type = session["metadata"]["product_type"].as_str();

                if let (Some(uid), Some(pt)) = (user_id, product_type) {
                    if let Some((default_cents, _, _, _)) = product_details(pt) {
                        let amount_cents = session["amount_total"]
                            .as_i64()
                            .unwrap_or(default_cents);
                        let currency = session["currency"].as_str().unwrap_or("usd");
                        let tx_id = Uuid::new_v4().to_string();
                        let now = Utc::now().to_rfc3339();

                        sqlx::query(
                            "INSERT OR IGNORE INTO transactions (id, user_id, stripe_session_id, product_type, amount_cents, currency, status, created_at) VALUES (?, ?, ?, ?, ?, ?, 'pending', ?)",
                        )
                        .bind(&tx_id)
                        .bind(uid)
                        .bind(session_id)
                        .bind(pt)
                        .bind(amount_cents)
                        .bind(currency)
                        .bind(&now)
                        .execute(&state.pool)
                        .await
                        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
                    }
                }
            }

            fulfill_transaction(&state, session_id).await?;
        }
    }

    Ok(StatusCode::OK)
}

async fn fulfill_transaction(state: &AppState, session_id: &str) -> Result<(), (StatusCode, String)> {
    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT id, user_id, product_type, status FROM transactions WHERE stripe_session_id = ?",
    )
    .bind(session_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let Some((tx_id, user_id, product_type, status)) = row else {
        return Ok(());
    };
    if status == "completed" {
        return Ok(()); // Idempotent
    }

    sqlx::query("UPDATE transactions SET status = 'completed' WHERE id = ?")
        .bind(&tx_id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if let Some((_, coins, energy_added, _)) = product_details(&product_type) {
        if product_type == "vip_pass" {
            let vip_until = (Utc::now() + Duration::days(14)).to_rfc3339();
            sqlx::query("UPDATE users SET is_vip = 1, vip_until = ? WHERE id = ?")
                .bind(&vip_until)
                .bind(&user_id)
                .execute(&state.pool)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        } else if energy_added > 0.0 {
            sqlx::query("UPDATE users SET energy_balance = energy_balance + ?, steel_balance = steel_balance + ? WHERE id = ?")
                .bind(energy_added)
                .bind(energy_added)
                .bind(&user_id)
                .execute(&state.pool)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        } else {
            sqlx::query("UPDATE users SET coins_balance = coins_balance + ? WHERE id = ?")
                .bind(coins)
                .bind(&user_id)
                .execute(&state.pool)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        }

        if let Ok(user) = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
            .bind(&user_id)
            .fetch_one(&state.pool)
            .await
        {
            let eng = state.engine.read().await;
            let (e_pm, s_pm) = crate::game::actions::compute_rates(&eng, &user_id);
            eng.send_to_user(
                &user_id,
                ServerEvent::EnergySync {
                    energy: user.energy_balance,
                    steel: user.steel_balance,
                    coins: user.coins_balance,
                    energy_per_min: e_pm,
                    steel_per_min: s_pm,
                },
            );
            eng.log_war_event(
                &state.pool,
                "vip_purchase",
                Some(&user_id),
                None,
                &format!("[BOUTIQUE] {} a débloqué {} !", user.username, product_type),
                true,
            )
            .await;
        }
    }

    Ok(())
}

#[derive(Deserialize)]
pub struct BuyEnergyRequest {
    pub pack: String, // "small" (25 coins -> 50 energy) | "large" (100 coins -> 250 energy)
}

#[derive(Serialize)]
pub struct BuyEnergyResponse {
    pub energy_balance: f64,
    pub coins_balance: i64,
}

pub async fn buy_energy_with_coins(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<BuyEnergyRequest>,
) -> Result<Json<BuyEnergyResponse>, (StatusCode, String)> {
    let (cost_coins, added_energy) = match payload.pack.as_str() {
        "small" => (25_i64, 50.0_f64),
        "large" => (100_i64, 250.0_f64),
        _ => return Err((StatusCode::BAD_REQUEST, "Pack inconnu".to_string())),
    };

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if user.coins_balance < cost_coins {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Coins insuffisants ({} 🪙 requis)", cost_coins),
        ));
    }

    let new_coins = user.coins_balance - cost_coins;
    let new_energy = user.energy_balance + added_energy;

    sqlx::query("UPDATE users SET coins_balance = ?, energy_balance = ? WHERE id = ?")
        .bind(new_coins)
        .bind(new_energy)
        .bind(&auth.user_id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let eng = state.engine.read().await;
    let (e_pm, s_pm) = crate::game::actions::compute_rates(&eng, &auth.user_id);
    eng.send_to_user(
        &auth.user_id,
        ServerEvent::EnergySync {
            energy: new_energy,
            steel: user.steel_balance,
            coins: new_coins,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );

    Ok(Json(BuyEnergyResponse {
        energy_balance: new_energy,
        coins_balance: new_coins,
    }))
}

#[derive(Deserialize)]
pub struct ResetCooldownRequest {
    pub target: String, // "airdrop" | "missile" | "all"
}

pub async fn reset_cooldown(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<ResetCooldownRequest>,
) -> Result<Json<User>, (StatusCode, String)> {
    let cost_coins: i64 = match payload.target.as_str() {
        "airdrop" => 50,
        "missile" => 100,
        "all" => 130,
        _ => return Err((StatusCode::BAD_REQUEST, "Cible de reset inconnue".to_string())),
    };

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if user.coins_balance < cost_coins {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Coins insuffisants ({} 🪙 requis)", cost_coins),
        ));
    }

    let new_coins = user.coins_balance - cost_coins;
    let query_str = match payload.target.as_str() {
        "airdrop" => "UPDATE users SET coins_balance = ?, last_airdrop_at = NULL WHERE id = ?",
        "missile" => "UPDATE users SET coins_balance = ?, last_missile_at = NULL, missiles_today = MAX(0, missiles_today - 1) WHERE id = ?",
        "all" => "UPDATE users SET coins_balance = ?, last_airdrop_at = NULL, last_missile_at = NULL, missiles_today = 0 WHERE id = ?",
        _ => unreachable!(),
    };

    sqlx::query(query_str)
        .bind(new_coins)
        .bind(&auth.user_id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let updated = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let eng = state.engine.read().await;
    let (e_pm, s_pm) = crate::game::actions::compute_rates(&eng, &auth.user_id);
    eng.send_to_user(
        &auth.user_id,
        ServerEvent::EnergySync {
            energy: updated.energy_balance,
            steel: updated.steel_balance,
            coins: updated.coins_balance,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );

    Ok(Json(updated))
}

#[derive(Deserialize)]
pub struct BroadcastRequest {
    pub message: String,
}

pub async fn send_broadcast(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<BroadcastRequest>,
) -> Result<Json<User>, (StatusCode, String)> {
    let msg: String = payload.message.trim().chars().take(120).collect();
    if msg.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Message vide".to_string()));
    }

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if user.coins_balance < 20 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Coins insuffisants (20 🪙 requis)".to_string(),
        ));
    }

    let new_coins = user.coins_balance - 20;
    sqlx::query("UPDATE users SET coins_balance = ? WHERE id = ?")
        .bind(new_coins)
        .bind(&auth.user_id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let updated = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let eng = state.engine.read().await;
    let _ = eng.tx.send(ServerEvent::GlobalBanner {
        username: updated.username.clone(),
        message: msg.clone(),
        color: updated.color_hex.clone(),
    });
    let (e_pm, s_pm) = crate::game::actions::compute_rates(&eng, &auth.user_id);
    eng.send_to_user(
        &auth.user_id,
        ServerEvent::EnergySync {
            energy: updated.energy_balance,
            steel: updated.steel_balance,
            coins: updated.coins_balance,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );
    eng.log_war_event(
        &state.pool,
        "global_banner",
        Some(&auth.user_id),
        None,
        &format!("📣 [MONDIAL] {} : {}", updated.username, msg),
        true,
    )
    .await;

    Ok(Json(updated))
}
