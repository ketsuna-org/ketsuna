import type {
  Army,
  BossInfo,
  Cell,
  Coalition,
  GoldenPixel,
  OwnerMeta,
  SeaLane,
  Season,
  StrategicNode,
  User,
  WarLogEntry,
} from '../types/game';

const TOKEN_KEY = 'ketsuna_jwt';

export function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setToken(token: string) {
  localStorage.setItem(TOKEN_KEY, token);
}

export function clearToken() {
  localStorage.removeItem(TOKEN_KEY);
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(options.headers as Record<string, string>),
  };
  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const res = await fetch(path, { ...options, headers });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `Erreur HTTP ${res.status}`);
  }
  if (res.status === 204) return undefined as T;
  return res.json();
}

export const api = {
  guestLogin: (username: string, color_hex: string, turnstile_token?: string) =>
    request<{ token: string; user: User }>('/api/auth/guest', {
      method: 'POST',
      body: JSON.stringify({ username, color_hex, turnstile_token }),
    }),

  login: (email: string, password: string) =>
    request<{ token: string; user: User }>('/api/auth/login', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    }),

  upgradeAccount: (email: string, password: string, provider = 'email') =>
    request<User>('/api/auth/upgrade', {
      method: 'POST',
      body: JSON.stringify({ email, password, provider }),
    }),

  me: () => request<User>('/api/auth/me'),

  getCanvas: () =>
    request<{
      season: Season;
      width: number;
      height: number;
      cells: Cell[];
      nodes: StrategicNode[];
      armies?: Army[];
      golden_pixels: GoldenPixel[];
      boss: BossInfo | null;
      owners?: Record<string, OwnerMeta>;
      sea_lanes?: SeaLane[];
    }>('/api/season/canvas'),

  getLeaderboard: () =>
    request<{
      players: Array<{
        user_id: string;
        username: string;
        color_hex: string;
        is_vip: boolean;
        pixels: number;
        territory_pct: number;
      }>;
      coalitions: Array<{ id: string; tag: string; name: string; pixels: number }>;
      boss: BossInfo | null;
    }>('/api/leaderboard'),

  getWarLogs: () => request<WarLogEntry[]>('/api/war-logs'),

  checkout: (product_type: string) =>
    request<{ checkout_url: string; simulated: boolean }>('/api/billing/checkout', {
      method: 'POST',
      body: JSON.stringify({ product_type }),
    }),

  buyEnergyWithCoins: (pack: 'small' | 'large') =>
    request<{ energy_balance: number; coins_balance: number }>('/api/billing/buy-energy', {
      method: 'POST',
      body: JSON.stringify({ pack }),
    }),

  resetCooldown: (target: 'airdrop' | 'missile' | 'all') =>
    request<User>('/api/billing/reset-cooldown', {
      method: 'POST',
      body: JSON.stringify({ target }),
    }),

  sendBroadcast: (message: string) =>
    request<User>('/api/billing/broadcast', {
      method: 'POST',
      body: JSON.stringify({ message }),
    }),

  getMyCoalition: () =>
    request<{ coalition: Coalition | null; member_count: number }>('/api/coalitions/me'),

  createCoalition: (tag: string, name: string) =>
    request<Coalition>('/api/coalitions', {
      method: 'POST',
      body: JSON.stringify({ tag, name }),
    }),

  joinCoalition: (invite_code: string) =>
    request<Coalition>('/api/coalitions/join', {
      method: 'POST',
      body: JSON.stringify({ invite_code }),
    }),

  postAnnouncement: (message: string) =>
    request<void>('/api/coalitions/announce', {
      method: 'POST',
      body: JSON.stringify({ message }),
    }),

  getHallOfFame: () => request<Season[]>('/api/season/hall-of-fame'),

  getSnapshots: (seasonId: string) =>
    request<Array<{ width: number; height: number; colors: string[]; created_at: string }>>(
      `/api/season/${seasonId}/snapshots`
    ),
};
