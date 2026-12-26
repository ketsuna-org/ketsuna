-- Saisons
CREATE TABLE IF NOT EXISTS seasons (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    starts_at TEXT NOT NULL,
    ends_at TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    timelapse_url TEXT
);

-- Utilisateurs (Invité -> Upgrade OAuth/Email)
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    auth_provider TEXT NOT NULL DEFAULT 'guest',
    email TEXT UNIQUE,
    password_hash TEXT,
    color_hex TEXT NOT NULL,
    is_guest INTEGER NOT NULL DEFAULT 1,
    is_vip INTEGER NOT NULL DEFAULT 0,
    vip_until TEXT,
    coins_balance INTEGER NOT NULL DEFAULT 0,
    energy_balance REAL NOT NULL DEFAULT 10.0,
    last_energy_sync TEXT NOT NULL,
    capital_x INTEGER,
    capital_y INTEGER,
    shield_until TEXT,
    last_missile_at TEXT,
    missiles_today INTEGER NOT NULL DEFAULT 0,
    missiles_day TEXT,
    last_airdrop_at TEXT,
    ads_today INTEGER NOT NULL DEFAULT 0,
    ads_day TEXT,
    created_at TEXT NOT NULL
);

-- Coalitions
CREATE TABLE IF NOT EXISTS coalitions (
    id TEXT PRIMARY KEY,
    tag TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    invite_code TEXT NOT NULL UNIQUE,
    announcement TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS coalition_members (
    coalition_id TEXT NOT NULL,
    user_id TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'member',
    joined_at TEXT NOT NULL,
    PRIMARY KEY (coalition_id, user_id)
);

-- Nœuds stratégiques (Villes / Mines)
CREATE TABLE IF NOT EXISTS strategic_nodes (
    id TEXT PRIMARY KEY,
    season_id TEXT NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    node_type TEXT NOT NULL,
    energy_per_min INTEGER NOT NULL DEFAULT 10,
    owner_id TEXT
);

-- Pixels Dorés VIP
CREATE TABLE IF NOT EXISTS golden_pixels (
    season_id TEXT NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    owner_id TEXT NOT NULL,
    message TEXT NOT NULL,
    link_url TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    PRIMARY KEY (season_id, x, y)
);

-- Snapshots & Journal de guerre
CREATE TABLE IF NOT EXISTS canvas_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    season_id TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    grid_blob BLOB NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS war_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    season_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    actor_id TEXT,
    target_id TEXT,
    message TEXT NOT NULL,
    is_vip_highlight INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- Monétisation & Anti-fraude
CREATE TABLE IF NOT EXISTS transactions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    stripe_session_id TEXT UNIQUE,
    product_type TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'usd',
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ad_reward_claims (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    reward_type TEXT NOT NULL,
    amount INTEGER NOT NULL,
    claimed_at TEXT NOT NULL
);
