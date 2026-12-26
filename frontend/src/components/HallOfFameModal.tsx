import React, { useEffect, useState } from 'react';
import { Crown, Film, X } from 'lucide-react';
import { api } from '../services/api';
import { useI18n } from '../i18n';
import type { Season } from '../types/game';

interface Props {
  onClose: () => void;
}

export const HallOfFameModal: React.FC<Props> = ({ onClose }) => {
  const { t } = useI18n();
  const [seasons, setSeasons] = useState<Season[]>([]);
  const [exporting, setExporting] = useState(false);

  useEffect(() => {
    api.getHallOfFame().then(setSeasons).catch(() => {});
  }, []);

  const handleExportTimelapse = async (seasonId: string) => {
    setExporting(true);
    try {
      const frames = await api.getSnapshots(seasonId);
      if (frames.length === 0) {
        alert(t('no_snapshot'));
        return;
      }
      const canvas = document.createElement('canvas');
      canvas.width = 540;
      canvas.height = 960;
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      const stream = canvas.captureStream(10);
      const recorder = new MediaRecorder(stream, { mimeType: 'video/webm' });
      const chunks: Blob[] = [];
      recorder.ondataavailable = (e) => chunks.push(e.data);
      recorder.onstop = () => {
        const blob = new Blob(chunks, { type: 'video/webm' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `ketsuna-timelapse-${seasonId.slice(0, 6)}.webm`;
        a.click();
      };

      recorder.start();
      for (const frame of frames) {
        ctx.fillStyle = '#020617';
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        const scale = Math.min(canvas.width / frame.width, canvas.height / frame.height);
        const ox = (canvas.width - frame.width * scale) / 2;
        const oy = (canvas.height - frame.height * scale) / 2;
        for (let i = 0; i < frame.colors.length; i++) {
          ctx.fillStyle = frame.colors[i];
          const x = i % frame.width;
          const y = Math.floor(i / frame.width);
          ctx.fillRect(ox + x * scale, oy + y * scale, scale, scale);
        }
        await new Promise((r) => setTimeout(r, 120));
      }
      recorder.stop();
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 backdrop-blur-sm p-4 font-mono">
      <div className="w-full max-w-md bg-tactical-grid border border-cyan-500/50 clip-chamfer p-5 shadow-2xl">
        <div className="flex items-center justify-between mb-4 pb-2 border-b border-slate-800">
          <h2 className="text-sm font-black tracking-wider uppercase text-amber-300 flex items-center gap-2">
            <Crown className="w-4 h-4 text-amber-400" /> {t('hof_title')}
          </h2>
          <button onClick={onClose} className="text-slate-400 hover:text-white"><X className="w-5 h-5" /></button>
        </div>

        <div className="space-y-2.5 max-h-80 overflow-y-auto">
          {seasons.map((s) => (
            <div key={s.id} className="p-3 rounded-xl bg-slate-800/80 border border-slate-700 flex items-center justify-between">
              <div>
                <div className="font-bold text-sm text-white">{s.name}</div>
                <div className="text-xs text-slate-400">{s.width}×{s.height} • {s.status}</div>
              </div>
              <button
                onClick={() => handleExportTimelapse(s.id)}
                disabled={exporting}
                className="px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold text-xs flex items-center gap-1 disabled:opacity-50"
              >
                <Film className="w-3.5 h-3.5" /> {exporting ? 'Export...' : '9:16'}
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
