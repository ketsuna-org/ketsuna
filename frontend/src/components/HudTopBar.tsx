import React, { useState } from 'react';
import { Crown, Flame, Coins, Zap, Cog, UserPlus, ShoppingBag, Trophy, Users, Newspaper, Volume2, VolumeX, Share2, Check } from 'lucide-react';
import { sound } from '../services/sound';
import { LANGS, useI18n, type Lang } from '../i18n';
import type { BossInfo, User } from '../types/game';

interface Props {
  user: User;
  energyPerMin: number;
  steelPerMin: number;
  boss: BossInfo | null;
  onOpenShop: () => void;
  onOpenUpgrade: () => void;
  onOpenLeaderboard: () => void;
  onOpenCoalition: () => void;
  onOpenWarLog: () => void;
  onOpenHallOfFame: () => void;
}

export const HudTopBar: React.FC<Props> = ({
  user,
  energyPerMin,
  steelPerMin,
  boss,
  onOpenShop,
  onOpenUpgrade,
  onOpenLeaderboard,
  onOpenCoalition,
  onOpenWarLog,
  onOpenHallOfFame,
}) => {
  const { lang, setLang, t } = useI18n();
  const [muted, setMuted] = useState(sound.isMuted());
  const [copied, setCopied] = useState(false);
  const progressPct = Math.round((user.energy_balance % 1) * 100);

  const handleShare = () => {
    const url = `${window.location.origin}/?ref=${encodeURIComponent(user.username)}`;
    navigator.clipboard.writeText(url).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 2200);
    }).catch(() => {});
  };

  return (
    <header className="fixed top-0 left-0 right-0 z-30 p-2 sm:p-3 flex flex-wrap items-center justify-between gap-2 pointer-events-none font-mono">
      <div className="flex items-center gap-2.5 bg-slate-950/95 backdrop-blur-md border border-cyan-500/40 clip-chamfer-sm px-3 py-1.5 pointer-events-auto shadow-[0_0_20px_rgba(6,182,212,0.15)]">
        <span className="w-2.5 h-2.5 shrink-0 border border-white/50" style={{ backgroundColor: user.color_hex }} />
        <span className="font-black text-xs tracking-wider text-white uppercase truncate max-w-[110px]">
          {user.username}
        </span>
        <div className="h-4 w-px bg-slate-800 mx-0.5" />
        <div className="flex flex-col">
          <div className="flex items-center gap-1 text-xs font-bold text-emerald-400">
            <Zap className="w-3.5 h-3.5" />
            <span>{Math.floor(user.energy_balance)}</span>
            <span className="text-[10px] text-emerald-300/70 font-normal">+{energyPerMin.toFixed(2)}/M</span>
          </div>
          <div className="w-20 h-1 bg-slate-900 overflow-hidden mt-0.5">
            <div className="h-full bg-emerald-400 transition-all duration-300" style={{ width: `${progressPct}%` }} />
          </div>
        </div>
        <div className="flex items-center gap-1 text-xs font-bold text-cyan-400">
          <Cog className="w-3.5 h-3.5" />
          <span>{Math.floor(user.steel_balance ?? 0)}</span>
          <span className="text-[10px] text-cyan-300/70 font-normal">+{steelPerMin.toFixed(2)}/M</span>
        </div>
        <span className="flex items-center gap-1 text-xs font-bold text-amber-400 ml-0.5">
          <Coins className="w-3.5 h-3.5" /> {user.coins_balance}
        </span>
      </div>

      {boss && (
        <div className="hidden md:flex items-center gap-2 bg-rose-950/90 border border-rose-500/60 clip-chamfer-sm px-3 py-1.5 pointer-events-auto text-xs uppercase tracking-wider">
          <Flame className="w-4 h-4 text-rose-400 animate-pulse" />
          <span className="font-black text-rose-200">
            {t('target_boss')} // {boss.username} ({boss.territory_pct.toFixed(1)}%)
          </span>
        </div>
      )}

      <div className="flex items-center gap-1.5 pointer-events-auto">
        <select
          value={lang}
          onChange={(e) => setLang(e.target.value as Lang)}
          aria-label="Language"
          className="px-2 py-1.5 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-cyan-300 text-xs font-bold uppercase cursor-pointer"
        >
          {LANGS.map((l) => (
            <option key={l} value={l} className="bg-slate-950 text-white">
              {l.toUpperCase()}
            </option>
          ))}
        </select>
        <button
          onClick={() => setMuted(sound.toggleMute())}
          title={muted ? t('mute_on') : t('mute_off')}
          className="p-2 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-slate-200"
        >
          {muted ? <VolumeX className="w-4 h-4 text-slate-500" /> : <Volume2 className="w-4 h-4 text-emerald-400" />}
        </button>
        <button
          onClick={handleShare}
          title={copied ? t('link_copied') : t('share_link')}
          className={`p-2 clip-chamfer-sm bg-slate-950/95 border text-slate-200 ${copied ? 'border-emerald-400' : 'border-slate-700 hover:border-cyan-400'}`}
        >
          {copied ? <Check className="w-4 h-4 text-emerald-400" /> : <Share2 className="w-4 h-4" />}
        </button>
        <button onClick={onOpenWarLog} title={t('war_log')} className="p-2 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-slate-200">
          <Newspaper className="w-4 h-4" />
        </button>
        <button onClick={onOpenLeaderboard} title={t('leaderboard')} className="p-2 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-slate-200">
          <Trophy className="w-4 h-4" />
        </button>
        <button onClick={onOpenCoalition} title={t('coalition')} className="p-2 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-slate-200">
          <Users className="w-4 h-4" />
        </button>
        <button onClick={onOpenHallOfFame} title={t('archives')} className="p-2 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-amber-400 text-amber-300">
          <Crown className="w-4 h-4" />
        </button>
        <button onClick={onOpenShop} className="px-3 py-2 clip-chamfer-sm bg-amber-400 hover:bg-amber-300 text-slate-950 font-black text-xs tracking-wider uppercase flex items-center gap-1.5">
          <ShoppingBag className="w-3.5 h-3.5" /> {t('shop_btn')}
        </button>
        {user.is_guest === 1 && (
          <button onClick={onOpenUpgrade} className="px-3 py-2 clip-chamfer-sm bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-400 text-cyan-200 font-bold text-xs tracking-wider uppercase flex items-center gap-1.5">
            <UserPlus className="w-3.5 h-3.5" /> {t('account_btn')}
          </button>
        )}
      </div>
    </header>
  );
};
