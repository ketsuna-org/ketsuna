import React from 'react';
import { Newspaper, X } from 'lucide-react';
import { useI18n } from '../i18n';
import type { WarLogEntry } from '../types/game';

interface Props {
  logs: WarLogEntry[];
  onClose: () => void;
}

export const WarLogPanel: React.FC<Props> = ({ logs, onClose }) => {
  const { t } = useI18n();
  return (
    <div className="fixed inset-y-0 right-0 z-40 w-full max-w-sm bg-tactical-grid backdrop-blur-md border-l border-cyan-500/40 p-4 flex flex-col shadow-2xl font-mono">
      <div className="flex items-center justify-between mb-3 pb-2 border-b border-slate-800">
        <h2 className="font-black text-xs tracking-widest uppercase text-cyan-300 flex items-center gap-2">
          <Newspaper className="w-4 h-4 text-amber-400" /> {t('warlog_title')}
        </h2>
        <button onClick={onClose} className="text-slate-400 hover:text-white"><X className="w-5 h-5" /></button>
      </div>
      <div className="flex-1 overflow-y-auto space-y-2 pr-1">
        {logs.length === 0 && <p className="text-xs text-slate-400">{t('no_events')}</p>}
        {logs.map((l) => (
          <div
            key={l.id}
            className={`p-2.5 clip-chamfer-sm text-xs border-l-2 ${
              l.is_vip_highlight
                ? 'bg-amber-500/10 border-amber-400 text-amber-200'
                : 'bg-slate-950/90 border-cyan-500/60 text-slate-200'
            }`}
          >
            <p>{l.message}</p>
          </div>
        ))}
      </div>
    </div>
  );
};
