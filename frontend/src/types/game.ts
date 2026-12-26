export interface Season {
  id: string;
  name: string;
  width: number;
  height: number;
  starts_at: string;
  ends_at: string;
  status: string;
  timelapse_url?: string | null;
}

export interface User {
  id: string;
  username: string;
  auth_provider: string;
  email?: string | null;
  color_hex: string;
  is_guest: number;
  is_vip: number;
  vip_until?: string | null;
  coins_balance: number;
  energy_balance: number;
  steel_balance: number;
  forced_march_until?: string | null;
  capital_x?: number | null;
  capital_y?: number | null;
  shield_until?: string | null;
  last_missile_at?: string | null;
  last_airdrop_at?: string | null;
  ads_today: number;
  last_ad_claim_at?: string | null;
}

export interface OwnerMeta {
  username: string;
  color_hex: string;
  is_bot: boolean;
}

export interface Cell {
  owner_id: string | null;
  color: string;
  hp: number;
  is_bunker: boolean;
  is_capital: boolean;
  is_vip: boolean;
  building?: string | null;
  building_level?: number;
  shielded?: boolean;
  is_water?: boolean;
}

export interface SeaLane {
  name: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

export interface Army {
  id: string;
  owner_id: string;
  color: string;
  unit_type: 'infantry' | 'tank' | 'artillery' | 'frigate' | 'transport' | 'battleship' | string;
  x: number;
  y: number;
  target_x?: number | null;
  target_y?: number | null;
  hp: number;
  max_hp: number;
  atk: number;
  move_interval_ms: number;
}

export interface StrategicNode {
  id: string;
  season_id: string;
  x: number;
  y: number;
  node_type: 'city' | 'mine';
  energy_per_min: number;
  owner_id: string | null;
}

export interface GoldenPixel {
  season_id: string;
  x: number;
  y: number;
  owner_id: string;
  message: string;
  link_url: string;
  created_at: string;
}

export interface BossInfo {
  user_id: string;
  username: string;
  color_hex: string;
  territory_pct: number;
  bounty_reward: string;
}

export interface WarLogEntry {
  id: number;
  event_type: string;
  message: string;
  is_vip_highlight: boolean | number;
  timestamp?: string;
  created_at?: string;
}

export interface Coalition {
  id: string;
  tag: string;
  name: string;
  owner_id: string;
  invite_code: string;
  announcement: string;
}

export type ToolType = 'pixel' | 'bunker' | 'airdrop' | 'missile' | 'emp' | 'golden';

export type ServerEvent =
  | {
      type: 'cell_delta';
      x: number;
      y: number;
      owner_id: string | null;
      color: string;
      hp: number;
      is_bunker: boolean;
      is_capital: boolean;
      is_vip: boolean;
      building?: string | null;
      building_level?: number;
      shielded?: boolean;
    }
  | {
      type: 'army_delta';
      army: Army;
    }
  | {
      type: 'army_removed';
      army_id: string;
    }
  | {
      type: 'war_log';
      id: number;
      event_type: string;
      message: string;
      is_vip_highlight: boolean;
      timestamp: string;
    }
  | {
      type: 'boss_bounty';
      user_id: string;
      username: string;
      territory_pct: number;
      bounty_reward: string;
    }
  | {
      type: 'canvas_expanded';
      new_width: number;
      new_height: number;
    }
  | {
      type: 'energy_sync';
      energy: number;
      steel?: number;
      coins: number;
      energy_per_min?: number;
      steel_per_min?: number;
    }
  | {
      type: 'fx';
      kind: string;
      x: number;
      y: number;
      count: number;
      from_x?: number | null;
      from_y?: number | null;
    }
  | {
      type: 'global_banner';
      username: string;
      message: string;
      color: string;
    }
  | {
      type: 'error';
      message: string;
    };
