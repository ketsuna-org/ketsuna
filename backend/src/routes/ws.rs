use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::StatusCode,
    response::IntoResponse,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc;

use crate::{
    auth::verify_jwt,
    game::{actions, armies},
    models::{ClientEvent, ServerEvent},
    AppState,
};

#[derive(Deserialize)]
pub struct WsQuery {
    pub token: String,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let claims = verify_jwt(&query.token, &state.config.jwt_secret)
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Token WebSocket invalide".to_string()))?;

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, claims.sub)))
}

async fn handle_socket(socket: WebSocket, state: AppState, user_id: String) {
    let (mut sender, mut receiver) = socket.split();

    let (user_tx, mut user_rx) = mpsc::unbounded_channel::<ServerEvent>();
    let mut broadcast_rx = {
        let mut eng = state.engine.write().await;
        eng.user_channels.insert(user_id.clone(), user_tx);
        eng.tx.subscribe()
    };

    let send_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                Ok(ev) = broadcast_rx.recv() => {
                    if let Ok(txt) = serde_json::to_string(&ev) {
                        if sender.send(Message::Text(txt.into())).await.is_err() {
                            break;
                        }
                    }
                }
                Some(ev) = user_rx.recv() => {
                    if let Ok(txt) = serde_json::to_string(&ev) {
                        if sender.send(Message::Text(txt.into())).await.is_err() {
                            break;
                        }
                    }
                }
                else => break,
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        if let Message::Text(text) = msg {
            let Ok(event) = serde_json::from_str::<ClientEvent>(&text) else {
                let eng = state.engine.read().await;
                eng.send_to_user(
                    &user_id,
                    ServerEvent::Error {
                        message: "Commande WebSocket invalide".to_string(),
                    },
                );
                continue;
            };

            let mut eng = state.engine.write().await;
            let res = match event {
                ClientEvent::PlacePixel { x, y, color } => {
                    actions::place_pixel(&mut eng, &state.pool, &user_id, x, y, color).await
                }
                ClientEvent::BuildBunker { x, y } => {
                    actions::build_bunker(&mut eng, &state.pool, &user_id, x, y).await
                }
                ClientEvent::BuildStructure { x, y, building } => {
                    actions::build_structure(&mut eng, &state.pool, &user_id, x, y, &building).await
                }
                ClientEvent::UpgradeBuilding { x, y, instant_coins } => {
                    actions::upgrade_building(&mut eng, &state.pool, &user_id, x, y, instant_coins).await
                }
                ClientEvent::RecruitArmy { x, y, unit_type, instant_coins } => {
                    armies::recruit_army(&mut eng, &state.pool, &user_id, x, y, &unit_type, instant_coins).await
                }
                ClientEvent::MoveArmy { army_id, target_x, target_y } => {
                    armies::move_army(&mut eng, &user_id, &army_id, target_x, target_y).await
                }
                ClientEvent::LaunchMissile { x, y } => {
                    actions::launch_missile(&mut eng, &state.pool, &user_id, x, y).await
                }
                ClientEvent::LaunchEmpMissile { x, y } => {
                    actions::launch_emp_missile(&mut eng, &state.pool, &user_id, x, y).await
                }
                ClientEvent::ShieldCity { x, y } => {
                    actions::shield_city(&mut eng, &state.pool, &user_id, x, y).await
                }
                ClientEvent::ActivateForcedMarch => {
                    actions::activate_forced_march(&mut eng, &state.pool, &user_id).await
                }
                ClientEvent::Airdrop { x, y } => {
                    actions::airdrop(&mut eng, &state.pool, &user_id, x, y).await
                }
                ClientEvent::PlaceGoldenPixel {
                    x,
                    y,
                    message,
                    link_url,
                } => {
                    actions::place_golden_pixel(
                        &mut eng,
                        &state.pool,
                        &user_id,
                        x,
                        y,
                        message,
                        link_url,
                    )
                    .await
                }
            };

            if let Err(err_msg) = res {
                eng.send_to_user(&user_id, ServerEvent::Error { message: err_msg });
            }
        }
    }

    send_task.abort();
    let mut eng = state.engine.write().await;
    eng.user_channels.remove(&user_id);
}
