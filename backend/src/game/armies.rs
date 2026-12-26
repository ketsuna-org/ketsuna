use chrono::{DateTime, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::{
    game::{actions, GameEngine},
    models::{Army, ServerEvent, User},
};

pub async fn recruit_army(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
    unit_type: &str,
    instant_coins: bool,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    let cell = engine.grid.get(x, y).cloned().unwrap();
    if cell.owner_id.as_deref() != Some(user_id) {
        return Err("Cette case ne vous appartient pas".to_string());
    }
    if cell.building.as_deref() != Some("barracks") {
        return Err("Vous devez recruter depuis une Caserne".to_string());
    }

    let (req_lv, e_cost, s_cost, c_cost, hp, atk, interval_ms) = match unit_type {
        "infantry" => (1, 10.0, 20.0, 10_i64, 25, 10, 1500_i64),
        "tank" => (2, 20.0, 50.0, 25_i64, 60, 25, 2000_i64),
        "artillery" => (3, 25.0, 80.0, 40_i64, 35, 45, 2800_i64),
        _ => return Err("Type d'unité inconnu".to_string()),
    };

    if !instant_coins && cell.building_level < req_lv {
        return Err(format!("Caserne Niv. {} requise pour {}", req_lv, unit_type));
    }

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    let mut new_energy = user.energy_balance;
    let mut new_steel = user.steel_balance;
    let mut new_coins = user.coins_balance;

    if instant_coins {
        if new_coins < c_cost {
            return Err(format!("Coins insuffisants ({} 🪙 requis)", c_cost));
        }
        new_coins -= c_cost;
    } else {
        if new_energy < e_cost || new_steel < s_cost {
            return Err(format!("Coût : {} ⚡ + {} ⚙️", e_cost, s_cost));
        }
        new_energy -= e_cost;
        new_steel -= s_cost;
    }

    sqlx::query("UPDATE users SET energy_balance = ?, steel_balance = ?, coins_balance = ? WHERE id = ?")
        .bind(new_energy)
        .bind(new_steel)
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let army = Army {
        id: Uuid::new_v4().to_string(),
        owner_id: user_id.to_string(),
        color: user.color_hex.clone(),
        unit_type: unit_type.to_string(),
        x,
        y,
        target_x: None,
        target_y: None,
        hp,
        max_hp: hp,
        atk,
        move_interval_ms: interval_ms,
        last_move_ms: Utc::now().timestamp_millis(),
    };

    engine.armies.push(army.clone());
    let _ = engine.tx.send(ServerEvent::ArmyDelta { army });

    let (e_pm, s_pm) = actions::compute_rates(engine, user_id);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: new_energy,
            steel: new_steel,
            coins: new_coins,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );
    Ok(())
}

pub async fn move_army(
    engine: &mut GameEngine,
    user_id: &str,
    army_id: &str,
    target_x: i32,
    target_y: i32,
) -> Result<(), String> {
    if !engine.grid.in_bounds(target_x, target_y) {
        return Err("Destination hors de la carte".to_string());
    }
    if engine.grid.get(target_x, target_y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let Some(army) = engine.armies.iter_mut().find(|a| a.id == army_id) else {
        return Err("Armée introuvable".to_string());
    };
    if army.owner_id != user_id {
        return Err("Cette armée ne vous appartient pas".to_string());
    }
    army.target_x = Some(target_x);
    army.target_y = Some(target_y);
    let _ = engine.tx.send(ServerEvent::ArmyDelta { army: army.clone() });
    Ok(())
}

pub async fn step_armies(engine: &mut GameEngine, pool: &SqlitePool) {
    let now_ms = Utc::now().timestamp_millis();
    let now = Utc::now();

    // Preload forced_march users
    let mut fast_users = std::collections::HashSet::new();
    let owner_ids: Vec<String> = engine.armies.iter().map(|a| a.owner_id.clone()).collect();
    for uid in owner_ids {
        if let Ok(Some(fm)) = sqlx::query_scalar::<_, Option<String>>(
            "SELECT forced_march_until FROM users WHERE id = ?",
        )
        .bind(&uid)
        .fetch_one(pool)
        .await
        {
            if let Ok(dt) = DateTime::parse_from_rfc3339(&fm) {
                if dt.with_timezone(&Utc) > now {
                    fast_users.insert(uid);
                }
            }
        }
    }

    let len = engine.armies.len();
    let mut removed_ids: Vec<String> = Vec::new();

    for i in 0..len {
        let army = engine.armies[i].clone();
        if removed_ids.contains(&army.id) {
            continue;
        }
        let (Some(tx), Some(ty)) = (army.target_x, army.target_y) else {
            continue;
        };
        if army.x == tx && army.y == ty {
            engine.armies[i].target_x = None;
            engine.armies[i].target_y = None;
            continue;
        }

        let eff_interval = if fast_users.contains(&army.owner_id) {
            army.move_interval_ms / 2
        } else {
            army.move_interval_ms
        };
        if now_ms - army.last_move_ms < eff_interval {
            continue;
        }

        let dx = (tx - army.x).signum();
        let dy = (ty - army.y).signum();
        let mut nx = if dx != 0 { army.x + dx } else { army.x };
        let mut ny = if dx != 0 { army.y } else { army.y + dy };
        if engine.grid.get(nx, ny).map(|c| c.is_water).unwrap_or(true) {
            let alt_x = army.x;
            let alt_y = if dy != 0 { army.y + dy } else { army.y };
            if !engine.grid.get(alt_x, alt_y).map(|c| c.is_water).unwrap_or(true) {
                nx = alt_x;
                ny = alt_y;
            } else {
                engine.armies[i].target_x = None;
                engine.armies[i].target_y = None;
                let _ = engine.tx.send(ServerEvent::ArmyDelta {
                    army: engine.armies[i].clone(),
                });
                continue;
            }
        }

        // Check enemy army on (nx, ny)
        if let Some(enemy_idx) = engine
            .armies
            .iter()
            .position(|a| a.x == nx && a.y == ny && a.owner_id != army.owner_id && !removed_ids.contains(&a.id))
        {
            engine.armies[enemy_idx].hp -= army.atk;
            engine.armies[i].hp -= engine.armies[enemy_idx].atk / 2;
            engine.armies[i].last_move_ms = now_ms;

            if engine.armies[enemy_idx].hp <= 0 {
                let eid = engine.armies[enemy_idx].id.clone();
                removed_ids.push(eid.clone());
                let _ = engine.tx.send(ServerEvent::ArmyRemoved { army_id: eid });
            } else {
                let _ = engine.tx.send(ServerEvent::ArmyDelta {
                    army: engine.armies[enemy_idx].clone(),
                });
            }

            if engine.armies[i].hp <= 0 {
                removed_ids.push(army.id.clone());
                let _ = engine.tx.send(ServerEvent::ArmyRemoved {
                    army_id: army.id.clone(),
                });
            } else {
                let _ = engine.tx.send(ServerEvent::ArmyDelta {
                    army: engine.armies[i].clone(),
                });
            }
            continue;
        }

        // Move onto (nx, ny)
        engine.armies[i].x = nx;
        engine.armies[i].y = ny;
        engine.armies[i].last_move_ms = now_ms;
        if nx == tx && ny == ty {
            engine.armies[i].target_x = None;
            engine.armies[i].target_y = None;
        }

        // Capture cell if not owned by army.owner_id
        if let Some(cell) = engine.grid.get(nx, ny).cloned() {
            if cell.owner_id.as_deref() != Some(&army.owner_id) {
                let shielded = cell
                    .shielded_until
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.with_timezone(&Utc) > now)
                    .unwrap_or(false);

                if !shielded {
                    // Conquest attrition
                    let attrition = if cell.owner_id.is_none() {
                        3
                    } else if cell.building.as_deref() == Some("fortress") {
                        15
                    } else if cell.is_bunker || cell.hp > 1 {
                        8
                    } else {
                        6
                    };
                    engine.armies[i].hp -= attrition;

                    // If target has multiple HP (Bunker/Fortress), damage it first
                    if cell.hp > 1 {
                        let dmg = (army.atk / 10).max(1) as u8;
                        let new_hp = cell.hp.saturating_sub(dmg);
                        if new_hp > 0 {
                            if let Some(c) = engine.grid.get_mut(nx, ny) {
                                c.hp = new_hp;
                            }
                            let _ = engine.tx.send(ServerEvent::CellDelta {
                                x: nx,
                                y: ny,
                                owner_id: cell.owner_id,
                                color: cell.color,
                                hp: new_hp,
                                is_bunker: cell.is_bunker,
                                is_capital: cell.is_capital,
                                is_vip: cell.is_vip,
                                building: cell.building,
                                building_level: cell.building_level,
                                shielded: false,
                            });
                            // Stay in front of fortification
                            engine.armies[i].x = army.x;
                            engine.armies[i].y = army.y;
                            if engine.armies[i].hp <= 0 {
                                removed_ids.push(army.id.clone());
                                let _ = engine.tx.send(ServerEvent::ArmyRemoved {
                                    army_id: army.id.clone(),
                                });
                            } else {
                                let _ = engine.tx.send(ServerEvent::ArmyDelta {
                                    army: engine.armies[i].clone(),
                                });
                            }
                            continue;
                        }
                    }

                    let prev_owner = cell.owner_id.clone();
                    let was_capital = cell.is_capital;
                    if let Some(c) = engine.grid.get_mut(nx, ny) {
                        c.owner_id = Some(army.owner_id.clone());
                        c.color = army.color.clone();
                        c.hp = 1;
                        c.is_bunker = false;
                        c.is_capital = false;
                        c.building = None;
                        c.building_level = 0;
                    }
                    let _ = engine.tx.send(ServerEvent::CellDelta {
                        x: nx,
                        y: ny,
                        owner_id: Some(army.owner_id.clone()),
                        color: army.color.clone(),
                        hp: 1,
                        is_bunker: false,
                        is_capital: false,
                        is_vip: false,
                        building: None,
                        building_level: 0,
                        shielded: false,
                    });

                    if was_capital {
                        if let Some(ref victim_id) = prev_owner {
                            if let Ok(conqueror) =
                                sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
                                    .bind(&army.owner_id)
                                    .fetch_one(pool)
                                    .await
                            {
                                actions::annex_empire_on_capital_fall(
                                    engine,
                                    pool,
                                    &conqueror,
                                    victim_id,
                                    nx,
                                    ny,
                                )
                                .await;
                            }
                        }
                    }

                    if engine.armies[i].hp <= 0 {
                        removed_ids.push(army.id.clone());
                        let _ = engine.tx.send(ServerEvent::ArmyRemoved {
                            army_id: army.id.clone(),
                        });
                        continue;
                    }
                }
            }
        }

        let _ = engine.tx.send(ServerEvent::ArmyDelta {
            army: engine.armies[i].clone(),
        });
    }

    if !removed_ids.is_empty() {
        engine.armies.retain(|a| !removed_ids.contains(&a.id));
    }
}
