use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Season {
    pub id: String,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub starts_at: String,
    pub ends_at: String,
    pub status: String,
    pub timelapse_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: String,
    pub username: String,
    pub auth_provider: String,
    pub email: Option<String>,
    #[serde(skip_serializing)]
    pub password_hash: Option<String>,
    pub color_hex: String,
    pub is_guest: i32,
    pub is_vip: i32,
    pub vip_until: Option<String>,
    pub coins_balance: i64,
    pub energy_balance: f64,
    pub steel_balance: f64,
    pub forced_march_until: Option<String>,
    pub last_energy_sync: String,
    pub capital_x: Option<i32>,
    pub capital_y: Option<i32>,
    pub shield_until: Option<String>,
    pub last_missile_at: Option<String>,
    pub missiles_today: i32,
    pub missiles_day: Option<String>,
    pub last_airdrop_at: Option<String>,
    pub ads_today: i32,
    pub ads_day: Option<String>,
    pub last_ad_claim_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct StrategicNode {
    pub id: String,
    pub season_id: String,
    pub x: i32,
    pub y: i32,
    pub node_type: String,
    pub energy_per_min: i32,
    pub owner_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct GoldenPixel {
    pub season_id: String,
    pub x: i32,
    pub y: i32,
    pub owner_id: String,
    pub message: String,
    pub link_url: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct WarLogEntry {
    pub id: i64,
    pub season_id: String,
    pub event_type: String,
    pub actor_id: Option<String>,
    pub target_id: Option<String>,
    pub message: String,
    pub is_vip_highlight: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Coalition {
    pub id: String,
    pub tag: String,
    pub name: String,
    pub owner_id: String,
    pub invite_code: String,
    pub announcement: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BossInfo {
    pub user_id: String,
    pub username: String,
    pub color_hex: String,
    pub territory_pct: f64,
    pub bounty_reward: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeaLane {
    pub name: String,
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Army {
    pub id: String,
    pub owner_id: String,
    pub color: String,
    pub unit_type: String, // "infantry" | "tank" | "artillery"
    pub x: i32,
    pub y: i32,
    pub target_x: Option<i32>,
    pub target_y: Option<i32>,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub move_interval_ms: i64,
    pub last_move_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientEvent {
    PlacePixel {
        x: i32,
        y: i32,
        color: Option<String>,
    },
    BuildBunker {
        x: i32,
        y: i32,
    },
    BuildStructure {
        x: i32,
        y: i32,
        building: String,
    },
    UpgradeBuilding {
        x: i32,
        y: i32,
        instant_coins: bool,
    },
    RecruitArmy {
        x: i32,
        y: i32,
        unit_type: String,
        instant_coins: bool,
    },
    MoveArmy {
        army_id: String,
        target_x: i32,
        target_y: i32,
    },
    LaunchMissile {
        x: i32,
        y: i32,
    },
    LaunchEmpMissile {
        x: i32,
        y: i32,
    },
    ShieldCity {
        x: i32,
        y: i32,
    },
    ActivateForcedMarch,
    Airdrop {
        x: i32,
        y: i32,
    },
    PlaceGoldenPixel {
        x: i32,
        y: i32,
        message: String,
        link_url: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    CellDelta {
        x: i32,
        y: i32,
        owner_id: Option<String>,
        color: String,
        hp: u8,
        is_bunker: bool,
        is_capital: bool,
        is_vip: bool,
        building: Option<String>,
        building_level: u8,
        shielded: bool,
    },
    ArmyDelta {
        army: Army,
    },
    ArmyRemoved {
        army_id: String,
    },
    WarLog {
        id: i64,
        event_type: String,
        message: String,
        is_vip_highlight: bool,
        timestamp: String,
    },
    BossBounty {
        user_id: String,
        username: String,
        territory_pct: f64,
        bounty_reward: String,
    },
    CanvasExpanded {
        new_width: i32,
        new_height: i32,
    },
    EnergySync {
        energy: f64,
        steel: f64,
        coins: i64,
        energy_per_min: f64,
        steel_per_min: f64,
    },
    Fx {
        kind: String,
        x: i32,
        y: i32,
        count: usize,
        #[serde(default)]
        from_x: Option<i32>,
        #[serde(default)]
        from_y: Option<i32>,
    },
    GlobalBanner {
        username: String,
        message: String,
        color: String,
    },
    Error {
        message: String,
    },
}
