ALTER TABLE users ADD COLUMN steel_balance REAL NOT NULL DEFAULT 50.0;
ALTER TABLE users ADD COLUMN forced_march_until TEXT;

CREATE TABLE IF NOT EXISTS armies (
    id TEXT PRIMARY KEY,
    season_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    unit_type TEXT NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    target_x INTEGER,
    target_y INTEGER,
    hp INTEGER NOT NULL,
    max_hp INTEGER NOT NULL,
    atk INTEGER NOT NULL,
    move_interval_ms INTEGER NOT NULL,
    created_at TEXT NOT NULL
);
