import React, { useEffect, useState } from 'react';
import { Trophy, X, Flame } from 'lucide-react';
import { api } from '../services/api';
import { useI18n } from '../i18n';
import type { BossInfo } from '../types/game';

interface Props {
  onClose: () => void;
}

export const LeaderboardPanel: React.FC<Props> = ({ onClose }) => {
  const { t } = useI18n();
  const [players, setPlayers] = useState<Array<{ user_id: string; username: string; color_hex: string; pixels: number; territory_pct: number }>>([]);
  const [coalitions, setCoalitions] = useState<Array<{ id: string; tag: string; name: string; pixels: number }>>([]);
  const [boss, setBoss] = useState<BossInfo | null>(null);

  useEffect(() => {
    api.getLeaderboard().then((d) => {
      setPlayers(d.players);
      setCoalitions(d.coalitions);
      setBoss(d.boss);
    });
  }, []);

  return (
    <div className="fixed inset-y-0 right-0 z-40 w-full max-w-sm bg-tactical-grid backdrop-blur-md border-l border-cyan-500/40 p-4 flex flex-col shadow-2xl overflow-y-auto font-mono">
      <div className="flex items-center justify-between mb-4 pb-2 border-b border-slate-800">
        <h2 className="font-black text-xs tracking-widest uppercase text-cyan-300 flex items-center gap-2">
          <Trophy className="w-4 h-4 text-amber-400" /> {t('leaderboard_title')}
        </h2>
        <button onClick={onClose} className="text-slate-400 hover:text-white"><X className="w-5 h-5" /></button>
      </div>

      {boss && (
        <div className="mb-4 p-3 clip-chamfer bg-rose-950/70 border border-rose-500/60 text-xs">
          <div className="flex items-center gap-1.5 font-black text-rose-300 mb-1 uppercase tracking-wider">
            <Flame className="w-4 h-4" /> {t('target_boss')} // {boss.username}
          </div>
          <p className="text-slate-300 font-mono">{boss.territory_pct.toFixed(1)}% {t('map_label')} // {boss.bounty_reward}</p>
        </div>
      )}

      <h3 className="text-[11px] font-bold uppercase tracking-widest text-cyan-400 mb-2">{t('top_commanders')}</h3>
      <div className="space-y-1.5 mb-5">
        {players.map((p, idx) => (
          <div key={p.user_id} className="flex items-center justify-between px-2.5 py-2 clip-chamfer-sm bg-slate-950/90 border border-slate-800 text-xs">
            <div className="flex items-center gap-2">
              <span className="text-slate-500 font-mono w-5">{String(idx + 1).padStart(2, '0')}</span>
              <span className="w-2.5 h-2.5 border border-white/40 shrink-0" style={{ backgroundColor: p.color_hex }} />
              <span className="font-bold text-white">{p.username}</span>
            </div>
            <span className="text-cyan-300 font-mono">{p.pixels} PX ({p.territory_pct}%)</span>
          </div>
        ))}
      </div>

      <h3 className="text-[11px] font-bold uppercase tracking-widest text-cyan-400 mb-2">{t('top_coalitions')}</h3>
      <div className="space-y-1.5">
        {coalitions.length === 0 && <p className="text-xs text-slate-500">{t('no_coalition')}</p>}
        {coalitions.map((c, idx) => (
          <div key={c.id} className="flex items-center justify-between px-2.5 py-2 clip-chamfer-sm bg-slate-950/90 border border-slate-800 text-xs">
            <span className="font-bold text-white">{String(idx + 1).padStart(2, '0')} [{c.tag}] {c.name}</span>
            <span className="text-cyan-300 font-mono">{c.pixels} PX</span>
          </div>
        ))}
      </div>
    </div>
  );
};
