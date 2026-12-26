use chrono::{DateTime, Duration, Utc};
use sqlx::SqlitePool;
use std::collections::{HashSet, VecDeque};

use crate::{
    game::GameEngine,
    models::{ServerEvent, User},
};

pub const PASSIVE_ENERGY_CAP: f64 = 200.0;
pub const PASSIVE_STEEL_CAP: f64 = 500.0;

pub fn compute_rates(engine: &GameEngine, user_id: &str) -> (f64, f64) {
    let mut px = 0.0;
    let mut city_e = 0.0;
    let mut city_s = 0.0;
    let mut mine_s = 0.0;

    for cell in &engine.grid.cells {
        if cell.owner_id.as_deref() == Some(user_id) {
            px += 1.0;
            if let Some(ref b) = cell.building {
                let lv = cell.building_level.max(1) as f64;
                if b == "city" {
                    city_e += lv * 1.0;
                    city_s += match cell.building_level {
                        1 => 1.0,
                        2 => 2.0,
                        _ => 4.0,
                    };
                } else if b == "mine" {
                    mine_s += match cell.building_level {
                        1 => 2.0,
                        2 => 5.0,
                        _ => 10.0,
                    };
                }
            }
        }
    }

    let node_bonus: f64 = engine
        .nodes
        .iter()
        .filter(|n| n.owner_id.as_deref() == Some(user_id))
        .map(|n| n.energy_per_min as f64)
        .sum();

    let energy_per_min = 0.25 + px * 0.003 + node_bonus + city_e;
    let steel_per_min = 0.50 + px * 0.005 + mine_s + city_s;
    (energy_per_min, steel_per_min)
}

pub fn compute_energy_per_min(engine: &GameEngine, user_id: &str, _is_vip: i32) -> f64 {
    compute_rates(engine, user_id).0
}

pub async fn place_capital(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user: &User,
) -> Result<(i32, i32, String), String> {
    let (x, y) = engine.grid.find_free_capital_spot();
    let shield_until = (Utc::now() + Duration::hours(2)).to_rfc3339();

    if let Some(cell) = engine.grid.get_mut(x, y) {
        cell.owner_id = Some(user.id.clone());
        cell.color = user.color_hex.clone();
        cell.hp = 1;
        cell.is_capital = true;
        cell.is_bunker = false;
        cell.is_vip = user.is_vip == 1;
    }

    sqlx::query("UPDATE users SET capital_x = ?, capital_y = ?, shield_until = ? WHERE id = ?")
        .bind(x)
        .bind(y)
        .bind(&shield_until)
        .bind(&user.id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user.id.clone()),
        color: user.color_hex.clone(),
        hp: 1,
        is_bunker: false,
        is_capital: true,
        is_vip: user.is_vip == 1,
        building: None,
        building_level: 0,
        shielded: false,
    });

    if let Ok(blob) = engine.grid.to_compressed_blob() {
        let _ = sqlx::query(
            "INSERT INTO canvas_snapshots (season_id, width, height, grid_blob, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&engine.season.id)
        .bind(engine.grid.width)
        .bind(engine.grid.height)
        .bind(&blob)
        .bind(Utc::now().to_rfc3339())
        .execute(pool)
        .await;
    }

    Ok((x, y, shield_until))
}

async fn is_capital_shielded(pool: &SqlitePool, owner_id: &str) -> bool {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT shield_until FROM users WHERE id = ?")
            .bind(owner_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();

    if let Some((Some(shield_str),)) = row {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&shield_str) {
            return dt.with_timezone(&Utc) > Utc::now();
        }
    }
    false
}

pub async fn place_pixel(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
    color_override: Option<String>,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    let owned_count = engine.grid.count_user_pixels(user_id);
    if owned_count > 0 && !engine.grid.has_adjacent_owned(x, y, user_id) {
        return Err("Vous devez conquérir depuis une case adjacente".to_string());
    }

    let target_cell = engine.grid.get(x, y).cloned().unwrap();
    if target_cell.is_water {
        return Err("Zone maritime infranchissable".to_string());
    }
    if target_cell.owner_id.as_deref() == Some(user_id) {
        return Err("Cette case vous appartient déjà".to_string());
    }

    // Dynamic combat cost: neutral = 5, enemy = 10 (or 5 with flank bonus >= 2 adjacent allies)
    let cost = if target_cell.owner_id.is_none() {
        5.0
    } else {
        let mut adj_ally = 0;
        for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            if let Some(c) = engine.grid.get(x + dx, y + dy) {
                if c.owner_id.as_deref() == Some(user_id) {
                    adj_ally += 1;
                }
            }
        }
        if adj_ally >= 2 { 5.0 } else { 10.0 }
    };

    if user.energy_balance < cost {
        return Err(format!("Énergie insuffisante ({} ⚡ requis)", cost));
    }

    if target_cell.is_capital {
        if let Some(ref owner) = target_cell.owner_id {
            if is_capital_shielded(pool, owner).await {
                return Err("Cette capitale est protégée par un bouclier débutant (2h)".to_string());
            }
        }
    }

    // Deduct energy
    let mut new_energy = user.energy_balance - cost;
    let mut new_coins = user.coins_balance;

    // Check bunker HP
    if target_cell.hp > 1 {
        let new_hp = target_cell.hp - 1;
        if let Some(c) = engine.grid.get_mut(x, y) {
            c.hp = new_hp;
        }
        sqlx::query("UPDATE users SET energy_balance = ? WHERE id = ?")
            .bind(new_energy)
            .bind(user_id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;

        let _ = engine.tx.send(ServerEvent::CellDelta {
            x,
            y,
            owner_id: target_cell.owner_id,
            color: target_cell.color,
            hp: new_hp,
            is_bunker: target_cell.is_bunker,
            is_capital: target_cell.is_capital,
            is_vip: target_cell.is_vip,
            building: None,
        building_level: 0,
        shielded: false,
    });
        let per_min = compute_energy_per_min(engine, user_id, user.is_vip);
        engine.send_to_user(
            user_id,
            ServerEvent::EnergySync {
                energy: new_energy,
                steel: 0.0,
            coins: new_coins,
                steel_per_min: 0.5,
            energy_per_min: per_min,
            },
        );
        return Ok(());
    }

    // Capture cell
    let color = color_override.unwrap_or_else(|| user.color_hex.clone());
    let prev_owner = target_cell.owner_id.clone();
    let becomes_capital = owned_count == 0;

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.owner_id = Some(user_id.to_string());
        c.color = color.clone();
        c.hp = 1;
        c.is_bunker = false;
        c.is_capital = becomes_capital;
        c.is_vip = false;
    }

    if becomes_capital {
        let _ = sqlx::query("UPDATE users SET capital_x = ?, capital_y = ? WHERE id = ?")
            .bind(x)
            .bind(y)
            .bind(user_id)
            .execute(pool)
            .await;
    }

    // Boss bounty check
    if let (Some(ref boss), Some(ref prev)) = (&engine.current_boss, &prev_owner) {
        if &boss.user_id == prev {
            new_energy += 3.0;
            new_coins += 1;
        }
    }

    sqlx::query("UPDATE users SET energy_balance = ?, coins_balance = ? WHERE id = ?")
        .bind(new_energy)
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    // Check strategic node capture
    if let Some(node) = engine.nodes.iter_mut().find(|n| n.x == x && n.y == y) {
        node.owner_id = Some(user_id.to_string());
        let _ = sqlx::query("UPDATE strategic_nodes SET owner_id = ? WHERE id = ?")
            .bind(user_id)
            .bind(&node.id)
            .execute(pool)
            .await;
        let label = if node.node_type == "city" { "Ville" } else { "Mine" };
        engine
            .log_war_event(
                pool,
                "node_captured",
                Some(user_id),
                prev_owner.as_deref(),
                &format!("⚔️ {} a capturé une {} en ({}, {}) !", user.username, label, x, y),
                user.is_vip == 1,
            )
            .await;
    }

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color,
        hp: 1,
        is_bunker: false,
        is_capital: false,
        is_vip: false,
        building: None,
        building_level: 0,
        shielded: false,
    });
    let per_min = compute_energy_per_min(engine, user_id, user.is_vip);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: new_energy,
            steel: 0.0,
            coins: new_coins,
            steel_per_min: 0.5,
            energy_per_min: per_min,
        },
    );

    // Check automatic encirclement of up to 64 cells
    capture_encircled_pockets(engine, pool, &user, x, y).await;

    if target_cell.is_capital {
        if let Some(ref victim_id) = prev_owner {
            if victim_id != user_id {
                annex_empire_on_capital_fall(engine, pool, &user, victim_id, x, y).await;
            }
        }
    }

    engine.refresh_boss(pool).await;
    engine.check_and_expand(pool).await;
    Ok(())
}

pub async fn build_structure(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
    building: &str,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let (e_cost, s_cost, hp, max_count) = match building {
        "city" => (20.0, 40.0, 3_u8, 5_usize),
        "barracks" => (15.0, 30.0, 2_u8, 5_usize),
        "mine" => (10.0, 20.0, 2_u8, 8_usize),
        "bunker" => (15.0, 20.0, 3_u8, 10_usize),
        "fortress" => (30.0, 60.0, 6_u8, 4_usize),
        "dca" => (20.0, 50.0, 2_u8, 5_usize),
        "port" => (20.0, 45.0, 3_u8, 4_usize),
        _ => return Err("Bâtiment inconnu".to_string()),
    };

    if building == "port" && !engine.grid.is_coastal(x, y) {
        return Err("Un Chantier Naval doit être construit sur une case côtière".to_string());
    }

    let cell = engine.grid.get(x, y).cloned().unwrap();
    if cell.is_water {
        return Err("Zone maritime infranchissable".to_string());
    }
    if cell.owner_id.as_deref() != Some(user_id) {
        return Err("Vous ne pouvez construire que sur vos propres cases".to_string());
    }
    if cell.building.is_some() {
        return Err("Un bâtiment est déjà présent sur cette case".to_string());
    }

    let count = engine
        .grid
        .cells
        .iter()
        .filter(|c| c.owner_id.as_deref() == Some(user_id) && c.building.as_deref() == Some(building))
        .count();
    if count >= max_count {
        return Err(format!("Limite atteinte : max {} {}", max_count, building));
    }

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.energy_balance < e_cost || user.steel_balance < s_cost {
        return Err(format!("Coût : {} ⚡ + {} ⚙️", e_cost, s_cost));
    }

    let new_energy = user.energy_balance - e_cost;
    let new_steel = user.steel_balance - s_cost;

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.building = Some(building.to_string());
        c.building_level = 1;
        c.hp = hp;
        c.is_bunker = building == "bunker" || building == "fortress";
    }

    sqlx::query("UPDATE users SET energy_balance = ?, steel_balance = ? WHERE id = ?")
        .bind(new_energy)
        .bind(new_steel)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color: cell.color,
        hp,
        is_bunker: building == "bunker",
        is_capital: cell.is_capital,
        is_vip: cell.is_vip,
        building: Some(building.to_string()),
        building_level: 1,
        shielded: false,
    });
    let (e_pm, s_pm) = compute_rates(engine, user_id);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: new_energy,
            steel: new_steel,
            coins: user.coins_balance,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );
    Ok(())
}

pub async fn upgrade_building(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
    instant_coins: bool,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let cell = engine.grid.get(x, y).cloned().unwrap();
    if cell.owner_id.as_deref() != Some(user_id) || cell.building.is_none() {
        return Err("Aucun bâtiment allié sur cette case".to_string());
    }
    if cell.building_level >= 3 {
        return Err("Niveau maximum (Niv. 3) atteint".to_string());
    }

    let next_lv = cell.building_level + 1;
    let (e_cost, s_cost, c_cost) = if next_lv == 2 {
        (15.0, 30.0, 15_i64)
    } else {
        (30.0, 70.0, 30_i64)
    };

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
            return Err(format!("Coût amélioration : {} ⚡ + {} ⚙️", e_cost, s_cost));
        }
        new_energy -= e_cost;
        new_steel -= s_cost;
    }

    let new_hp = if cell.building.as_deref() == Some("fortress") {
        if next_lv == 2 { 10 } else { 15 }
    } else if cell.building.as_deref() == Some("bunker") {
        if next_lv == 2 { 5 } else { 8 }
    } else {
        cell.hp + 1
    };

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.building_level = next_lv;
        c.hp = new_hp;
    }

    sqlx::query("UPDATE users SET energy_balance = ?, steel_balance = ?, coins_balance = ? WHERE id = ?")
        .bind(new_energy)
        .bind(new_steel)
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color: cell.color,
        hp: new_hp,
        is_bunker: cell.is_bunker,
        is_capital: cell.is_capital,
        is_vip: cell.is_vip,
        building: cell.building,
        building_level: next_lv,
        shielded: false,
    });
    let (e_pm, s_pm) = compute_rates(engine, user_id);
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

pub async fn shield_city(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let cell = engine.grid.get(x, y).cloned().unwrap();
    if cell.owner_id.as_deref() != Some(user_id)
        || (!cell.is_capital && cell.building.as_deref() != Some("city"))
    {
        return Err("Ciblez une Capitale ou une Ville alliée".to_string());
    }

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.coins_balance < 25 {
        return Err("Coût Bouclier 2h : 25 🪙".to_string());
    }
    let new_coins = user.coins_balance - 25;
    let until = (Utc::now() + Duration::hours(2)).to_rfc3339();

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.shielded_until = Some(until);
    }

    sqlx::query("UPDATE users SET coins_balance = ? WHERE id = ?")
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color: cell.color,
        hp: cell.hp,
        is_bunker: cell.is_bunker,
        is_capital: cell.is_capital,
        is_vip: cell.is_vip,
        building: cell.building,
        building_level: cell.building_level,
        shielded: true,
    });
    let (e_pm, s_pm) = compute_rates(engine, user_id);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: user.energy_balance,
            steel: user.steel_balance,
            coins: new_coins,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );
    Ok(())
}

pub async fn activate_forced_march(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
) -> Result<(), String> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.coins_balance < 15 {
        return Err("Coût Marche Forcée (×2 vitesse, 10m) : 15 🪙".to_string());
    }
    let new_coins = user.coins_balance - 15;
    let until = (Utc::now() + Duration::minutes(10)).to_rfc3339();

    sqlx::query("UPDATE users SET coins_balance = ?, forced_march_until = ? WHERE id = ?")
        .bind(new_coins)
        .bind(&until)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let (e_pm, s_pm) = compute_rates(engine, user_id);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: user.energy_balance,
            steel: user.steel_balance,
            coins: new_coins,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );
    Ok(())
}

pub async fn launch_emp_missile(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    cx: i32,
    cy: i32,
) -> Result<(), String> {
    if !engine.grid.in_bounds(cx, cy) {
        return Err("Cible hors de la carte".to_string());
    }
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.coins_balance < 150 {
        return Err("Coût Missile EMP (perce DCA) : 150 🪙".to_string());
    }
    if let Some(ref last) = user.last_missile_at {
        if let Ok(dt) = DateTime::parse_from_rfc3339(last) {
            let elapsed = Utc::now() - dt.with_timezone(&Utc);
            if elapsed < Duration::hours(1) {
                let rem = 60 - elapsed.num_minutes();
                return Err(format!("EMP en cooldown ({} min restantes)", rem));
            }
        }
    }
    let new_coins = user.coins_balance - 150;
    let now_str = Utc::now().to_rfc3339();
    let mut fallen_capitals: Vec<(String, i32, i32)> = Vec::new();

    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = cx + dx;
            let y = cy + dy;
            if !engine.grid.in_bounds(x, y) {
                continue;
            }
            let cell = engine.grid.get(x, y).cloned().unwrap();
            if cell.is_water {
                continue;
            }
            let cell_shielded = cell
                .shielded_until
                .as_deref()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc) > Utc::now())
                .unwrap_or(false);
            if cell_shielded {
                continue;
            }
            if cell.is_capital {
                if let Some(ref owner) = cell.owner_id {
                    if is_capital_shielded(pool, owner).await {
                        continue;
                    }
                    if owner != user_id {
                        fallen_capitals.push((owner.clone(), x, y));
                    }
                }
            }
            if let Some(c) = engine.grid.get_mut(x, y) {
                c.owner_id = Some(user_id.to_string());
                c.color = user.color_hex.clone();
                c.hp = 1;
                c.is_bunker = false;
                c.is_capital = false;
                c.is_vip = false;
                c.building = None;
                c.building_level = 0;
            }
            let _ = engine.tx.send(ServerEvent::CellDelta {
                x,
                y,
                owner_id: Some(user_id.to_string()),
                color: user.color_hex.clone(),
                hp: 1,
                is_bunker: false,
                is_capital: false,
                is_vip: false,
                building: None,
                building_level: 0,
                shielded: false,
            });
        }
    }

    sqlx::query("UPDATE users SET coins_balance = ? WHERE id = ?")
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let (e_pm, s_pm) = compute_rates(engine, user_id);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: user.energy_balance,
            steel: user.steel_balance,
            coins: new_coins,
            energy_per_min: e_pm,
            steel_per_min: s_pm,
        },
    );
    let _ = engine.tx.send(ServerEvent::Fx {
        kind: "emp".to_string(),
        x: cx,
        y: cy,
        count: 9,
        from_x: user.capital_x,
        from_y: user.capital_y,
    });
    engine
        .log_war_event(
            pool,
            "emp_strike",
            Some(user_id),
            None,
            &format!("⚡💥 {} a tiré un Missile EMP en ({}, {}) !", user.username, cx, cy),
            true,
        )
        .await;

    for (victim_id, vx, vy) in fallen_capitals {
        annex_empire_on_capital_fall(engine, pool, &user, &victim_id, vx, vy).await;
    }
    engine.refresh_boss(pool).await;
    engine.check_and_expand(pool).await;
    Ok(())
}

pub async fn annex_empire_on_capital_fall(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    conqueror: &User,
    victim_id: &str,
    cx: i32,
    cy: i32,
) {
    // Check if victim has a fallback City
    let mut best_city: Option<(i32, i32, u8)> = None;
    for y in 0..engine.grid.height {
        for x in 0..engine.grid.width {
            if let Some(c) = engine.grid.get(x, y) {
                if c.owner_id.as_deref() == Some(victim_id) && c.building.as_deref() == Some("city") {
                    if best_city.map(|(_, _, blv)| c.building_level > blv).unwrap_or(true) {
                        best_city = Some((x, y, c.building_level));
                    }
                }
            }
        }
    }

    if let Some((nx, ny, _)) = best_city {
        if let Some(c) = engine.grid.get_mut(nx, ny) {
            c.is_capital = true;
            let _ = engine.tx.send(ServerEvent::CellDelta {
                x: nx,
                y: ny,
                owner_id: c.owner_id.clone(),
                color: c.color.clone(),
                hp: c.hp,
                is_bunker: c.is_bunker,
                is_capital: true,
                is_vip: c.is_vip,
                building: c.building.clone(),
                building_level: c.building_level,
                shielded: false,
            });
        }
        let _ = sqlx::query("UPDATE users SET capital_x = ?, capital_y = ? WHERE id = ?")
            .bind(nx)
            .bind(ny)
            .bind(victim_id)
            .execute(pool)
            .await;

        let victim_name: String = sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
            .bind(victim_id)
            .fetch_one(pool)
            .await
            .unwrap_or_else(|_| "Ennemi".to_string());

        engine
            .log_war_event(
                pool,
                "capital_relocated",
                Some(&conqueror.id),
                Some(victim_id),
                &format!(
                    "🏙️ La Capitale de {} est tombée, mais son gouvernement s'est replié dans une Ville en ({}, {}) !",
                    victim_name, nx, ny
                ),
                true,
            )
            .await;
        return;
    }
    let w = engine.grid.width;
    let h = engine.grid.height;
    let mut annexed = 0usize;

    for y in 0..h {
        for x in 0..w {
            let is_victim = engine
                .grid
                .get(x, y)
                .and_then(|c| c.owner_id.as_deref())
                == Some(victim_id);
            if is_victim {
                if let Some(c) = engine.grid.get_mut(x, y) {
                    c.owner_id = Some(conqueror.id.clone());
                    c.color = conqueror.color_hex.clone();
                    c.hp = 1;
                    c.is_bunker = false;
                    c.is_capital = false;
                    c.is_vip = false;
                }
                annexed += 1;
                let _ = engine.tx.send(ServerEvent::CellDelta {
                    x,
                    y,
                    owner_id: Some(conqueror.id.clone()),
                    color: conqueror.color_hex.clone(),
                    hp: 1,
                    is_bunker: false,
                    is_capital: false,
                    is_vip: false,
                    building: None,
        building_level: 0,
        shielded: false,
    });
            }
        }
    }

    for node in engine.nodes.iter_mut() {
        if node.owner_id.as_deref() == Some(victim_id) {
            node.owner_id = Some(conqueror.id.clone());
            let _ = sqlx::query("UPDATE strategic_nodes SET owner_id = ? WHERE id = ?")
                .bind(&conqueror.id)
                .bind(&node.id)
                .execute(pool)
                .await;
        }
    }

    let _ = sqlx::query("UPDATE users SET capital_x = NULL, capital_y = NULL WHERE id = ?")
        .bind(victim_id)
        .execute(pool)
        .await;

    if let Ok(row) = sqlx::query_as::<_, (f64, i64)>(
        "UPDATE users SET energy_balance = energy_balance + 15.0, coins_balance = coins_balance + 5 WHERE id = ? RETURNING energy_balance, coins_balance",
    )
    .bind(&conqueror.id)
    .fetch_one(pool)
    .await
    {
        let per_min = compute_energy_per_min(engine, &conqueror.id, conqueror.is_vip);
        engine.send_to_user(
            &conqueror.id,
            ServerEvent::EnergySync {
                energy: row.0,
                steel: 0.0,
            coins: row.1,
                steel_per_min: 0.5,
            energy_per_min: per_min,
            },
        );
    }

    let victim_name: String = sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
        .bind(victim_id)
        .fetch_one(pool)
        .await
        .unwrap_or_else(|_| "Ennemi".to_string());

    let _ = engine.tx.send(ServerEvent::Fx {
        kind: "encircle".to_string(),
        x: cx,
        y: cy,
        count: annexed + 1,
        from_x: None,
        from_y: None,
    });

    engine
        .log_war_event(
            pool,
            "capital_fall",
            Some(&conqueror.id),
            Some(victim_id),
            &format!(
                "👑💀 {} a pris la Capitale de {} et annexé son empire ({} cases) !",
                conqueror.username,
                victim_name,
                annexed + 1
            ),
            true,
        )
        .await;
}

async fn capture_encircled_pockets(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user: &User,
    cx: i32,
    cy: i32,
) {
    let w = engine.grid.width;
    let h = engine.grid.height;
    let mut total_captured = 0usize;

    for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
        let sx = cx + dx;
        let sy = cy + dy;
        if !engine.grid.in_bounds(sx, sy) {
            continue;
        }
        let Some(start_cell) = engine.grid.get(sx, sy) else {
            continue;
        };
        // Only encircle ENEMY pockets (never free-farm neutral land)
        if start_cell.owner_id.is_none() || start_cell.owner_id.as_deref() == Some(&user.id) {
            continue;
        }

        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        let mut pocket = Vec::new();
        let mut enclosed = true;

        queue.push_back((sx, sy));
        visited.insert((sx, sy));

        while let Some((px, py)) = queue.pop_front() {
            if px == 0 || py == 0 || px == w - 1 || py == h - 1 {
                enclosed = false;
                break;
            }
            if pocket.len() >= 16 {
                enclosed = false;
                break;
            }
            if let Some(cell) = engine.grid.get(px, py) {
                if cell.owner_id.is_none() {
                    enclosed = false;
                    break;
                }
                if cell.is_capital {
                    if let Some(ref owner) = cell.owner_id {
                        if is_capital_shielded(pool, owner).await {
                            enclosed = false;
                            break;
                        }
                    }
                }
            }
            pocket.push((px, py));

            for (ndx, ndy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                let nx = px + ndx;
                let ny = py + ndy;
                if !engine.grid.in_bounds(nx, ny) {
                    enclosed = false;
                    continue;
                }
                if visited.contains(&(nx, ny)) {
                    continue;
                }
                if engine.grid.get(nx, ny).map(|c| c.is_water).unwrap_or(false) {
                    enclosed = false;
                    continue;
                }
                if engine.grid.get(nx, ny).and_then(|c| c.owner_id.as_deref()) == Some(&user.id) {
                    continue;
                }
                visited.insert((nx, ny));
                queue.push_back((nx, ny));
            }
        }

        if enclosed && !pocket.is_empty() {
            total_captured += pocket.len();
            for (px, py) in pocket {
                if let Some(c) = engine.grid.get_mut(px, py) {
                    c.owner_id = Some(user.id.clone());
                    c.color = user.color_hex.clone();
                    c.hp = 1;
                    c.is_bunker = false;
                    c.is_capital = false;
                    c.is_vip = false;
                }
                let _ = engine.tx.send(ServerEvent::CellDelta {
                    x: px,
                    y: py,
                    owner_id: Some(user.id.clone()),
                    color: user.color_hex.clone(),
                    hp: 1,
                    is_bunker: false,
                    is_capital: false,
                    is_vip: false,
                    building: None,
        building_level: 0,
        shielded: false,
    });
            }
        }
    }

    if total_captured > 0 {
        let _ = engine.tx.send(ServerEvent::Fx {
            kind: "encircle".to_string(),
            x: cx,
            y: cy,
            count: total_captured,
            from_x: None,
            from_y: None,
        });
        if total_captured >= 3 {
            engine
                .log_war_event(
                    pool,
                    "encirclement",
                    Some(&user.id),
                    None,
                    &format!("🎯 {} a encerclé et capturé {} cases !", user.username, total_captured),
                    user.is_vip == 1,
                )
                .await;
        }
    }
}

pub async fn build_bunker(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.energy_balance < 15.0 || user.coins_balance < 5 {
        return Err("Coût Bunker : 15 ⚡ + 5 🪙".to_string());
    }
    if engine.grid.count_user_bunkers(user_id) >= 10 {
        return Err("Limite atteinte : max 10 Bunkers actifs".to_string());
    }

    let cell = engine.grid.get(x, y).cloned().unwrap();
    if cell.is_water {
        return Err("Zone maritime infranchissable".to_string());
    }
    if cell.owner_id.as_deref() != Some(user_id) {
        return Err("Vous ne pouvez fortifier que vos propres cases".to_string());
    }
    if cell.is_bunker {
        return Err("Cette case est déjà un Bunker".to_string());
    }

    let new_energy = user.energy_balance - 15.0;
    let new_coins = user.coins_balance - 5;

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.is_bunker = true;
        c.hp = 3;
    }

    sqlx::query("UPDATE users SET energy_balance = ?, coins_balance = ? WHERE id = ?")
        .bind(new_energy)
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color: cell.color,
        hp: 3,
        is_bunker: true,
        is_capital: cell.is_capital,
        is_vip: cell.is_vip,
        building: None,
        building_level: 0,
        shielded: false,
    });
    let per_min = compute_energy_per_min(engine, user_id, user.is_vip);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: new_energy,
            steel: 0.0,
            coins: new_coins,
            steel_per_min: 0.5,
            energy_per_min: per_min,
        },
    );
    Ok(())
}

pub async fn airdrop(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.coins_balance < 15 {
        return Err("Coût Parachutage : 15 🪙".to_string());
    }

    if let Some(ref last) = user.last_airdrop_at {
        if let Ok(dt) = DateTime::parse_from_rfc3339(last) {
            let elapsed = Utc::now() - dt.with_timezone(&Utc);
            if elapsed < Duration::minutes(30) {
                let rem = 30 - elapsed.num_minutes();
                return Err(format!("Parachutage en cooldown ({} min restantes)", rem));
            }
        }
    }

    let cell = engine.grid.get(x, y).cloned().unwrap();
    if cell.is_capital {
        if let Some(ref owner) = cell.owner_id {
            if is_capital_shielded(pool, owner).await {
                return Err("Impossible de parachuter sur une capitale sous bouclier".to_string());
            }
        }
    }

    let new_coins = user.coins_balance - 15;
    let now = Utc::now().to_rfc3339();

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.owner_id = Some(user_id.to_string());
        c.color = user.color_hex.clone();
        c.hp = 1;
        c.is_bunker = false;
        c.is_capital = false;
        c.is_vip = false;
    }

    sqlx::query("UPDATE users SET coins_balance = ?, last_airdrop_at = ? WHERE id = ?")
        .bind(new_coins)
        .bind(&now)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color: user.color_hex.clone(),
        hp: 1,
        is_bunker: false,
        is_capital: false,
        is_vip: false,
        building: None,
        building_level: 0,
        shielded: false,
    });
    let per_min = compute_energy_per_min(engine, user_id, user.is_vip);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: user.energy_balance,
            steel: 0.0,
            coins: new_coins,
            steel_per_min: 0.5,
            energy_per_min: per_min,
        },
    );
    engine
        .log_war_event(
            pool,
            "airdrop",
            Some(user_id),
            None,
            &format!("🪂 {} a parachuté une tête de pont en ({}, {}) !", user.username, x, y),
            user.is_vip == 1,
        )
        .await;

    if cell.is_capital {
        if let Some(ref victim_id) = cell.owner_id {
            if victim_id != user_id {
                annex_empire_on_capital_fall(engine, pool, &user, victim_id, x, y).await;
            }
        }
    }

    engine.refresh_boss(pool).await;
    engine.check_and_expand(pool).await;
    Ok(())
}

pub async fn launch_missile(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    cx: i32,
    cy: i32,
) -> Result<(), String> {
    if !engine.grid.in_bounds(cx, cy) {
        return Err("Cible hors de la carte".to_string());
    }
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.coins_balance < 30 {
        return Err("Coût Missile 3×3 : 30 🪙".to_string());
    }

    if let Some(ref last) = user.last_missile_at {
        if let Ok(dt) = DateTime::parse_from_rfc3339(last) {
            let elapsed = Utc::now() - dt.with_timezone(&Utc);
            if elapsed < Duration::hours(1) {
                let rem = 60 - elapsed.num_minutes();
                return Err(format!("Missile en cooldown ({} min restantes)", rem));
            }
        }
    }

    let today = Utc::now().format("%Y-%m-%d").to_string();
    let missiles_today = if user.missiles_day.as_deref() == Some(&today) {
        user.missiles_today
    } else {
        0
    };
    if missiles_today >= 5 {
        return Err("Limite journalière atteinte : max 5 Missiles / jour".to_string());
    }

    let new_coins = user.coins_balance - 30;
    let now = Utc::now().to_rfc3339();

    // Check enemy DCA interception
    let mut intercepted_by: Option<(i32, i32)> = None;
    for y in 0..engine.grid.height {
        for x in 0..engine.grid.width {
            if let Some(c) = engine.grid.get(x, y) {
                if c.building.as_deref() == Some("dca") && c.owner_id.as_deref() != Some(user_id) {
                    let rad = match c.building_level {
                        1 => 3,
                        2 => 4,
                        _ => 6,
                    };
                    if (x - cx).abs() <= rad && (y - cy).abs() <= rad {
                        intercepted_by = Some((x, y));
                        break;
                    }
                }
            }
        }
        if intercepted_by.is_some() {
            break;
        }
    }

    if let Some((dx, dy)) = intercepted_by {
        sqlx::query(
            "UPDATE users SET coins_balance = ?, last_missile_at = ?, missiles_today = ?, missiles_day = ? WHERE id = ?",
        )
        .bind(new_coins)
        .bind(&now)
        .bind(missiles_today + 1)
        .bind(&today)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

        let (e_pm, s_pm) = compute_rates(engine, user_id);
        engine.send_to_user(
            user_id,
            ServerEvent::EnergySync {
                energy: user.energy_balance,
                steel: user.steel_balance,
                coins: new_coins,
                energy_per_min: e_pm,
                steel_per_min: s_pm,
            },
        );
        let _ = engine.tx.send(ServerEvent::Fx {
            kind: "dca_intercept".to_string(),
            x: dx,
            y: dy,
            count: 1,
            from_x: None,
            from_y: None,
        });
        engine
            .log_war_event(
                pool,
                "dca_intercept",
                Some(user_id),
                None,
                &format!("📡 Une Tourelle DCA a intercepté le missile de {} en ({}, {}) !", user.username, dx, dy),
                false,
            )
            .await;
        return Ok(());
    }

    let mut fallen_capitals: Vec<(String, i32, i32)> = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = cx + dx;
            let y = cy + dy;
            if !engine.grid.in_bounds(x, y) {
                continue;
            }
            let cell = engine.grid.get(x, y).cloned().unwrap();
            if cell.is_water {
                continue;
            }
            if cell.is_capital {
                if let Some(ref owner) = cell.owner_id {
                    if is_capital_shielded(pool, owner).await {
                        continue;
                    }
                    if owner != user_id {
                        fallen_capitals.push((owner.clone(), x, y));
                    }
                }
            }
            if let Some(c) = engine.grid.get_mut(x, y) {
                c.owner_id = Some(user_id.to_string());
                c.color = user.color_hex.clone();
                c.hp = 1;
                c.is_bunker = false;
                c.is_capital = false;
                c.is_vip = false;
            }
            let _ = engine.tx.send(ServerEvent::CellDelta {
                x,
                y,
                owner_id: Some(user_id.to_string()),
                color: user.color_hex.clone(),
                hp: 1,
                is_bunker: false,
                is_capital: false,
                is_vip: false,
                building: None,
        building_level: 0,
        shielded: false,
    });
        }
    }

    sqlx::query(
        "UPDATE users SET coins_balance = ?, last_missile_at = ?, missiles_today = ?, missiles_day = ? WHERE id = ?",
    )
    .bind(new_coins)
    .bind(&now)
    .bind(missiles_today + 1)
    .bind(&today)
    .bind(user_id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;

    let per_min = compute_energy_per_min(engine, user_id, user.is_vip);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: user.energy_balance,
            steel: 0.0,
            coins: new_coins,
            steel_per_min: 0.5,
            energy_per_min: per_min,
        },
    );
    let _ = engine.tx.send(ServerEvent::Fx {
        kind: "missile".to_string(),
        x: cx,
        y: cy,
        count: 9,
        from_x: user.capital_x,
        from_y: user.capital_y,
    });
    engine
        .log_war_event(
            pool,
            "missile_strike",
            Some(user_id),
            None,
            &format!("🚀 {} a lancé un Missile 3×3 en ({}, {}) !", user.username, cx, cy),
            user.is_vip == 1,
        )
        .await;

    for (victim_id, vx, vy) in fallen_capitals {
        annex_empire_on_capital_fall(engine, pool, &user, &victim_id, vx, vy).await;
    }

    engine.refresh_boss(pool).await;
    engine.check_and_expand(pool).await;
    Ok(())
}

pub async fn place_golden_pixel(
    engine: &mut GameEngine,
    pool: &SqlitePool,
    user_id: &str,
    x: i32,
    y: i32,
    message: String,
    link_url: Option<String>,
) -> Result<(), String> {
    if !engine.grid.in_bounds(x, y) {
        return Err("Coordonnées hors de la carte".to_string());
    }
    if engine.grid.get(x, y).map(|c| c.is_water).unwrap_or(true) {
        return Err("Zone maritime infranchissable".to_string());
    }
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    if user.coins_balance < 10 {
        return Err("Coût Pixel Doré : 10 🪙".to_string());
    }

    let clean_link = link_url.unwrap_or_default().trim().to_string();
    if !clean_link.is_empty() && !clean_link.starts_with("https://") {
        return Err("Le lien doit commencer par https://".to_string());
    }

    let new_coins = user.coins_balance - 10;
    let now = Utc::now().to_rfc3339();
    let msg_trimmed: String = message.trim().chars().take(140).collect();

    if let Some(c) = engine.grid.get_mut(x, y) {
        c.owner_id = Some(user_id.to_string());
        c.color = "#fbbf24".to_string();
        c.hp = 1;
        c.is_vip = true;
    }

    sqlx::query(
        "INSERT OR REPLACE INTO golden_pixels (season_id, x, y, owner_id, message, link_url, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&engine.season.id)
    .bind(x)
    .bind(y)
    .bind(user_id)
    .bind(&msg_trimmed)
    .bind(&clean_link)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;

    sqlx::query("UPDATE users SET coins_balance = ? WHERE id = ?")
        .bind(new_coins)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    let _ = engine.tx.send(ServerEvent::CellDelta {
        x,
        y,
        owner_id: Some(user_id.to_string()),
        color: "#fbbf24".to_string(),
        hp: 1,
        is_bunker: false,
        is_capital: false,
        is_vip: true,
        building: None,
        building_level: 0,
        shielded: false,
    });
    let per_min = compute_energy_per_min(engine, user_id, user.is_vip);
    engine.send_to_user(
        user_id,
        ServerEvent::EnergySync {
            energy: user.energy_balance,
            steel: 0.0,
            coins: new_coins,
            steel_per_min: 0.5,
            energy_per_min: per_min,
        },
    );
    engine
        .log_war_event(
            pool,
            "golden_pixel",
            Some(user_id),
            None,
            &format!("✨ [VIP] {} a posé un Pixel Doré en ({}, {}) : « {} »", user.username, x, y, msg_trimmed),
            true,
        )
        .await;

    Ok(())
}

