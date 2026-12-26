import React, { useEffect, useState } from 'react';
import { Crosshair, Shield, Plane, Rocket, Sparkles, Zap, Paintbrush } from 'lucide-react';
import type { ToolType, User } from '../types/game';
import { useI18n } from '../i18n';

interface Props {
  user: User;
  activeTool: ToolType;
  paintMode: boolean;
  onTogglePaint: () => void;
  onSelectTool: (t: ToolType) => void;
  onOpenShop: () => void;
  onQuickReset: (target: 'airdrop' | 'missile') => void;
}

function formatRemaining(iso: string | null | undefined, minutes: number, now: number): string | null {
  if (!iso) return null;
  const end = new Date(iso).getTime() + minutes * 60_000;
  const diff = Math.ceil((end - now) / 1000);
  if (diff <= 0) return null;
  const m = Math.floor(diff / 60);
  const s = diff % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export const ActionToolbar: React.FC<Props> = ({
  user,
  activeTool,
  paintMode,
  onTogglePaint,
  onSelectTool,
  onOpenShop,
  onQuickReset,
}) => {
  const { t } = useI18n();
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);

  const dropCd = formatRemaining(user.last_airdrop_at, 30, now);
  const missileCd = formatRemaining(user.last_missile_at, 60, now);

  const tools: Array<{ id: ToolType; label: string; sub: string; icon: React.ReactNode; onCooldown?: boolean }> = [
    { id: 'pixel', label: t('pixel'), sub: '5-10 EN', icon: <Crosshair className="w-4 h-4" /> },
    {
      id: 'airdrop',
      label: t('drop'),
      sub: dropCd ? `RESET 50 CR (${dropCd})` : '15 CR',
      icon: <Plane className="w-4 h-4" />,
      onCooldown: Boolean(dropCd),
    },
    {
      id: 'missile',
      label: t('missile'),
      sub: missileCd ? `RESET 100 CR (${missileCd})` : '30 CR',
      icon: <Rocket className="w-4 h-4" />,
      onCooldown: Boolean(missileCd),
    },
    { id: 'emp', label: t('emp'), sub: '150 CR', icon: <Sparkles className="w-4 h-4 text-cyan-400" /> },
    { id: 'golden', label: t('golden_pixel'), sub: '10 CR', icon: <Sparkles className="w-4 h-4" /> },
  ];

  return (
    <div className="fixed bottom-3 left-1/2 -translate-x-1/2 z-30 flex items-center gap-1.5 bg-slate-950/95 backdrop-blur-md border border-cyan-500/40 clip-chamfer p-1.5 shadow-[0_0_25px_rgba(6,182,212,0.18)] max-w-[96vw] overflow-x-auto font-mono uppercase">
      <button
        onClick={onTogglePaint}
        title={t('brush_tip')}
        className={`flex flex-col items-center px-2.5 py-1.5 clip-chamfer-sm text-xs transition shrink-0 ${
          paintMode
            ? 'bg-cyan-400 text-slate-950 font-black'
            : 'text-slate-300 hover:bg-slate-900'
        }`}
      >
        <Paintbrush className="w-4 h-4" />
        <span className="mt-0.5">{t('brush')}</span>
        <span className={`text-[10px] ${paintMode ? 'text-slate-900' : 'text-slate-500'}`}>
          {paintMode ? 'ON' : 'OFF'}
        </span>
      </button>

      <div className="w-px h-8 bg-slate-800 mx-0.5 shrink-0" />

      {tools.map((tool) => {
        const active = activeTool === tool.id;
        return (
          <button
            key={tool.id}
            onClick={() => {
              if (tool.onCooldown && (tool.id === 'airdrop' || tool.id === 'missile')) {
                onQuickReset(tool.id);
              } else {
                onSelectTool(tool.id);
              }
            }}
            title={tool.onCooldown ? t('click_reset') : tool.label}
            className={`flex flex-col items-center px-3 py-1.5 clip-chamfer-sm text-xs transition shrink-0 ${
              tool.onCooldown
                ? 'bg-sky-500/15 border border-sky-500/40 text-sky-300 hover:bg-sky-500/25'
                : active
                  ? 'bg-amber-400 text-slate-950 font-black'
                  : 'text-slate-300 hover:bg-slate-900'
            }`}
          >
            {tool.icon}
            <span className="mt-0.5">{tool.label}</span>
            <span className={`text-[10px] ${active && !tool.onCooldown ? 'text-slate-900' : 'text-slate-500'}`}>{tool.sub}</span>
          </button>
        );
      })}
      <div className="w-px h-8 bg-slate-800 mx-0.5 shrink-0" />
      <button
        onClick={onOpenShop}
        className="flex flex-col items-center px-3 py-1.5 clip-chamfer-sm bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-400/50 text-emerald-300 text-xs font-bold shrink-0"
      >
        <Zap className="w-4 h-4" />
        <span className="mt-0.5">+EN / AC</span>
        <span className="text-[10px] text-emerald-400">{t('packs')}</span>
      </button>
    </div>
  );
};
