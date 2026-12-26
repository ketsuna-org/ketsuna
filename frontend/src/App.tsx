import React, { useEffect, useRef, useState } from 'react';
import { api, clearToken, getToken } from './services/api';
import { KetsunaWs } from './services/ws';
import { sound } from './services/sound';
import { useI18n } from './i18n';
import type {
  Army,
  BossInfo,
  Cell,
  GoldenPixel,
  OwnerMeta,
  SeaLane,
  ServerEvent,
  StrategicNode,
  ToolType,
  User,
  WarLogEntry,
} from './types/game';
import { GameCanvas, type FxWave } from './components/GameCanvas';
import { OnboardingModal } from './components/OnboardingModal';
import { HudTopBar } from './components/HudTopBar';
import { ActionToolbar } from './components/ActionToolbar';
import { TacticalPanel } from './components/TacticalPanel';
import { ShopModal } from './components/ShopModal';
import { UpgradeModal } from './components/UpgradeModal';
import { WarLogPanel } from './components/WarLogPanel';
import { LeaderboardPanel } from './components/LeaderboardPanel';
import { CoalitionPanel } from './components/CoalitionPanel';
import { HallOfFameModal } from './components/HallOfFameModal';

export function App() {
  const { t } = useI18n();
  const [user, setUser] = useState<User | null>(null);
  const [width, setWidth] = useState(100);
  const [height, setHeight] = useState(100);
  const [cells, setCells] = useState<Cell[]>([]);
  const [nodes, setNodes] = useState<StrategicNode[]>([]);
  const [armies, setArmies] = useState<Army[]>([]);
  const [seaLanes, setSeaLanes] = useState<SeaLane[]>([]);
  const [selectedCell, setSelectedCell] = useState<{ x: number; y: number } | null>(null);
  const [selectedArmyId, setSelectedArmyId] = useState<string | null>(null);
  const [goldenPixels, setGoldenPixels] = useState<GoldenPixel[]>([]);
  const [owners, setOwners] = useState<Record<string, OwnerMeta>>({});
  const [fxWaves, setFxWaves] = useState<FxWave[]>([]);
  const [energyPerMin, setEnergyPerMin] = useState(0.25);
  const [steelPerMin, setSteelPerMin] = useState(0.5);
  const [paintMode, setPaintMode] = useState(false);
  const [boss, setBoss] = useState<BossInfo | null>(null);
  const [warLogs, setWarLogs] = useState<WarLogEntry[]>([]);
  const [activeTool, setActiveTool] = useState<ToolType>('pixel');
  const [toast, setToast] = useState<string | null>(null);
  const [globalBanner, setGlobalBanner] = useState<{ username: string; message: string; color: string } | null>(null);

  const [modal, setModal] = useState<'none' | 'shop' | 'upgrade' | 'warlog' | 'leaderboard' | 'coalition' | 'hof'>('none');
  const wsRef = useRef<KetsunaWs | null>(null);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3500);
  };

  const loadInitialData = async () => {
    const [canvasData, logs] = await Promise.all([api.getCanvas(), api.getWarLogs()]);
    setWidth(canvasData.width);
    setHeight(canvasData.height);
    setCells(canvasData.cells);
    setNodes(canvasData.nodes);
    setArmies(canvasData.armies ?? []);
    setGoldenPixels(canvasData.golden_pixels);
    setOwners(canvasData.owners ?? {});
    setBoss(canvasData.boss);
    setSeaLanes(canvasData.sea_lanes ?? []);
    setWarLogs(logs);
  };

  useEffect(() => {
    loadInitialData().catch(() => {});
    const token = getToken();
    if (token) {
      api
        .me()
        .then((u) => setUser(u))
        .catch(() => clearToken());
    }
  }, []);

  useEffect(() => {
    const token = getToken();
    if (!user || !token) return;

    const ws = new KetsunaWs(token, (ev: ServerEvent) => {
      if (ev.type === 'cell_delta') {
        setCells((prev) => {
          const next = [...prev];
          const idx = ev.y * width + ev.x;
          if (idx >= 0 && idx < next.length) {
            next[idx] = {
              owner_id: ev.owner_id,
              color: ev.color,
              hp: ev.hp,
              is_bunker: ev.is_bunker,
              is_capital: ev.is_capital,
              is_vip: ev.is_vip,
              building: ev.building,
              building_level: ev.building_level,
              shielded: ev.shielded,
              is_water: next[idx]?.is_water,
            };
          }
          return next;
        });
      } else if (ev.type === 'army_delta') {
        setArmies((prev) => {
          const idx = prev.findIndex((a) => a.id === ev.army.id);
          if (idx >= 0) {
            const next = [...prev];
            next[idx] = ev.army;
            return next;
          }
          if (ev.army.owner_id === user.id) {
            setSelectedArmyId(ev.army.id);
            showToast(t('army_ready'));
          }
          return [...prev, ev.army];
        });
      } else if (ev.type === 'army_removed') {
        setArmies((prev) => prev.filter((a) => a.id !== ev.army_id));
      } else if (ev.type === 'energy_sync') {
        setUser((u) =>
          u
            ? {
                ...u,
                energy_balance: ev.energy,
                steel_balance: ev.steel ?? u.steel_balance,
                coins_balance: ev.coins,
              }
            : u
        );
        if (ev.energy_per_min !== undefined) setEnergyPerMin(ev.energy_per_min);
        if (ev.steel_per_min !== undefined) setSteelPerMin(ev.steel_per_min);
      } else if (ev.type === 'fx') {
        if (ev.kind === 'encircle') sound.playEncircle();
        if (ev.kind === 'missile') sound.playMissile();
        const wave: FxWave = {
          id: Date.now() + Math.random(),
          kind: ev.kind,
          x: ev.x,
          y: ev.y,
          fromX: ev.from_x ?? undefined,
          fromY: ev.from_y ?? undefined,
          createdAt: Date.now(),
        };
        setFxWaves((prev) => [...prev.slice(-10), wave]);
      } else if (ev.type === 'war_log') {
        setWarLogs((prev) => [ev, ...prev].slice(0, 40));
      } else if (ev.type === 'boss_bounty') {
        setBoss({
          user_id: ev.user_id,
          username: ev.username,
          color_hex: '#ef4444',
          territory_pct: ev.territory_pct,
          bounty_reward: ev.bounty_reward,
        });
      } else if (ev.type === 'canvas_expanded') {
        loadInitialData().catch(() => {});
        api.me().then(setUser).catch(() => {});
        showToast(`[CARTE] Carte du Monde agrandie à ${ev.new_width}x${ev.new_height} !`);
      } else if (ev.type === 'global_banner') {
        setGlobalBanner({ username: ev.username, message: ev.message, color: ev.color });
        setTimeout(() => setGlobalBanner(null), 60_000);
      } else if (ev.type === 'error') {
        sound.playError();
        showToast(ev.message);
        if (ev.message.includes('Énergie insuffisante')) {
          setModal('shop');
        }
      }
    });

    wsRef.current = ws;
    return () => ws.close();
  }, [user?.id, width]);

  const handleQuickReset = async (target: 'airdrop' | 'missile') => {
    if (!user) return;
    const cost = target === 'airdrop' ? 50 : 100;
    if (user.coins_balance < cost) {
      showToast(`Coins insuffisants (${cost} 🪙 requis) — Ouverture de la Boutique`);
      setModal('shop');
      return;
    }
    try {
      const updated = await api.resetCooldown(target);
      setUser(updated);
      sound.playPop();
      setActiveTool(target);
      showToast(`⚡ Cooldown réinitialisé (-${cost} 🪙) — Prêt !`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : 'Erreur reset');
    }
  };

  const handleCellClick = (x: number, y: number, isPaintDrag = false) => {
    if (!wsRef.current) return;

    if (isPaintDrag) {
      const clickedCell = cells[y * width + x];
      if (clickedCell?.owner_id === user?.id) return;
      sound.playPop();
      wsRef.current.send({ type: 'place_pixel', x, y });
      return;
    }

    // If an army is selected, send move order
    if (selectedArmyId) {
      wsRef.current.send({ type: 'move_army', army_id: selectedArmyId, target_x: x, target_y: y });
      setSelectedArmyId(null);
      sound.playPop();
      return;
    }

    // Check if clicking own army
    const clickedArmy = armies.find((a) => a.x === x && a.y === y && a.owner_id === user?.id);
    if (clickedArmy && activeTool === 'pixel') {
      setSelectedArmyId(clickedArmy.id);
      setSelectedCell({ x, y });
      return;
    }

    // Check if clicking own existing cell (open tactical panel)
    const clickedCell = cells[y * width + x];
    if (clickedCell?.owner_id === user?.id && activeTool === 'pixel') {
      setSelectedCell({ x, y });
      return;
    }
    setSelectedCell(null);

    if (activeTool === 'pixel') {
      sound.playPop();
      wsRef.current.send({ type: 'place_pixel', x, y });
    } else if (activeTool === 'bunker') {
      wsRef.current.send({ type: 'build_bunker', x, y });
    } else if (activeTool === 'airdrop') {
      wsRef.current.send({ type: 'airdrop', x, y });
      setTimeout(() => api.me().then(setUser).catch(() => {}), 400);
    } else if (activeTool === 'missile') {
      wsRef.current.send({ type: 'launch_missile', x, y });
      setTimeout(() => api.me().then(setUser).catch(() => {}), 400);
    } else if (activeTool === 'emp') {
      wsRef.current.send({ type: 'launch_emp_missile', x, y });
    } else if (activeTool === 'golden') {
      const message = window.prompt('Message du Pixel Doré VIP (max 140 car.) :');
      if (!message) return;
      const link_url = window.prompt('Lien https:// optionnel :') || undefined;
      wsRef.current.send({ type: 'place_golden_pixel', x, y, message, link_url });
    }
  };

  return (
    <div className="relative w-full h-full bg-slate-950">
      <GameCanvas
        width={width}
        height={height}
        cells={cells}
        nodes={nodes}
        armies={armies}
        goldenPixels={goldenPixels}
        owners={owners}
        fxWaves={fxWaves}
        boss={boss}
        seaLanes={seaLanes}
        activeTool={activeTool}
        paintMode={paintMode}
        selectedArmyId={selectedArmyId}
        userId={user?.id}
        capitalX={user?.capital_x}
        capitalY={user?.capital_y}
        onCellClick={handleCellClick}
      />

      {!user && <OnboardingModal onSuccess={(u) => { setUser(u); loadInitialData(); }} />}

      {user && (
        <>
          <HudTopBar
            user={user}
            energyPerMin={energyPerMin}
            steelPerMin={steelPerMin}
            boss={boss}
            onOpenShop={() => setModal('shop')}
            onOpenUpgrade={() => setModal('upgrade')}
            onOpenLeaderboard={() => setModal('leaderboard')}
            onOpenCoalition={() => setModal('coalition')}
            onOpenWarLog={() => setModal('warlog')}
            onOpenHallOfFame={() => setModal('hof')}
          />
          {selectedCell && cells[selectedCell.y * width + selectedCell.x]?.owner_id === user.id && (
            <TacticalPanel
              x={selectedCell.x}
              y={selectedCell.y}
              cell={cells[selectedCell.y * width + selectedCell.x]}
              army={armies.find((a) => a.id === selectedArmyId) ?? armies.find((a) => a.x === selectedCell.x && a.y === selectedCell.y && a.owner_id === user.id)}
              isOrdering={Boolean(selectedArmyId)}
              onSelectArmy={(id) => setSelectedArmyId(id)}
              onClose={() => { setSelectedCell(null); setSelectedArmyId(null); }}
              onBuild={(building) => {
                sound.playPop();
                wsRef.current?.send({ type: 'build_structure', x: selectedCell.x, y: selectedCell.y, building });
              }}
              onUpgrade={(instantCoins) => {
                sound.playPop();
                wsRef.current?.send({ type: 'upgrade_building', x: selectedCell.x, y: selectedCell.y, instant_coins: instantCoins });
              }}
              onRecruit={(unitType, instantCoins) => {
                sound.playPop();
                wsRef.current?.send({ type: 'recruit_army', x: selectedCell.x, y: selectedCell.y, unit_type: unitType, instant_coins: instantCoins });
              }}
              onShieldCity={() => wsRef.current?.send({ type: 'shield_city', x: selectedCell.x, y: selectedCell.y })}
              onForcedMarch={() => wsRef.current?.send({ type: 'activate_forced_march' })}
            />
          )}
          <ActionToolbar
            user={user}
            activeTool={activeTool}
            paintMode={paintMode}
            onTogglePaint={() => setPaintMode((p) => !p)}
            onSelectTool={setActiveTool}
            onOpenShop={() => setModal('shop')}
            onQuickReset={handleQuickReset}
          />
        </>
      )}

      {selectedArmyId && (
        <div className="fixed top-16 left-1/2 -translate-x-1/2 z-40 px-4 py-2 clip-chamfer-sm bg-cyan-500/95 text-slate-950 text-xs font-mono font-black shadow-2xl flex items-center gap-3 uppercase">
          <span>ORDRE DE MARCHE ACTIF // CLIQUEZ SUR LA DESTINATION</span>
          <button
            onClick={() => setSelectedArmyId(null)}
            className="px-2 py-0.5 bg-slate-950 text-cyan-300 text-[10px]"
          >
            ANNULER
          </button>
        </div>
      )}

      {globalBanner && (
        <div className="fixed top-16 left-1/2 -translate-x-1/2 z-40 px-4 py-2 clip-chamfer-sm bg-amber-400/95 text-slate-950 text-xs font-mono font-black shadow-2xl flex items-center gap-2 max-w-[92vw] uppercase">
          <span className="w-2.5 h-2.5 shrink-0 border border-slate-950" style={{ backgroundColor: globalBanner.color }} />
          <span>RADIO // {globalBanner.username} : {globalBanner.message}</span>
        </div>
      )}

      {toast && (
        <div className="fixed top-28 left-1/2 -translate-x-1/2 z-50 px-4 py-2 clip-chamfer-sm bg-rose-950/95 border border-rose-500/60 text-rose-200 text-xs font-mono font-bold shadow-xl uppercase">
          {toast}
        </div>
      )}

      {modal === 'shop' && user && (
        <ShopModal
          user={user}
          onClose={() => setModal('none')}
          onPurchased={() => api.me().then(setUser)}
        />
      )}

      {modal === 'upgrade' && (
        <UpgradeModal
          onClose={() => setModal('none')}
          onUpgraded={(u) => setUser(u)}
        />
      )}

      {modal === 'warlog' && <WarLogPanel logs={warLogs} onClose={() => setModal('none')} />}
      {modal === 'leaderboard' && <LeaderboardPanel onClose={() => setModal('none')} />}
      {modal === 'coalition' && user && (
        <CoalitionPanel
          isGuest={user.is_guest === 1}
          onClose={() => setModal('none')}
          onNeedUpgrade={() => setModal('upgrade')}
        />
      )}
      {modal === 'hof' && <HallOfFameModal onClose={() => setModal('none')} />}
    </div>
  );
}

export default App;
