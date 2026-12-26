import React, { useEffect, useState } from 'react';
import { Users, X, Copy } from 'lucide-react';
import { api } from '../services/api';
import { useI18n } from '../i18n';
import type { Coalition } from '../types/game';

interface Props {
  isGuest: boolean;
  onClose: () => void;
  onNeedUpgrade: () => void;
}

export const CoalitionPanel: React.FC<Props> = ({ isGuest, onClose, onNeedUpgrade }) => {
  const { t } = useI18n();
  const [coalition, setCoalition] = useState<Coalition | null>(null);
  const [memberCount, setMemberCount] = useState(0);
  const [tag, setTag] = useState('');
  const [name, setName] = useState('');
  const [inviteCode, setInviteCode] = useState('');
  const [error, setError] = useState('');

  const load = () => {
    api.getMyCoalition().then((d) => {
      setCoalition(d.coalition);
      setMemberCount(d.member_count);
    }).catch(() => {});
  };

  useEffect(() => {
    load();
  }, []);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isGuest) return onNeedUpgrade();
    setError('');
    try {
      const c = await api.createCoalition(tag, name);
      setCoalition(c);
      setMemberCount(1);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur');
    }
  };

  const handleJoin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isGuest) return onNeedUpgrade();
    setError('');
    try {
      const c = await api.joinCoalition(inviteCode);
      setCoalition(c);
      load();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur');
    }
  };

  return (
    <div className="fixed inset-y-0 right-0 z-40 w-full max-w-sm bg-tactical-grid backdrop-blur-md border-l border-cyan-500/40 p-4 flex flex-col shadow-2xl overflow-y-auto font-mono">
      <div className="flex items-center justify-between mb-4 pb-2 border-b border-slate-800">
        <h2 className="font-black text-xs tracking-widest uppercase text-cyan-300 flex items-center gap-2">
          <Users className="w-4 h-4 text-sky-400" /> COALITION
        </h2>
        <button onClick={onClose} className="text-slate-400 hover:text-white"><X className="w-5 h-5" /></button>
      </div>

      {coalition ? (
        <div className="space-y-4">
          <div className="p-4 rounded-xl bg-slate-800/80 border border-slate-700">
            <div className="text-lg font-black text-white">[{coalition.tag}] {coalition.name}</div>
            <p className="text-xs text-slate-400 mt-1">{memberCount} {t('members_label')}</p>
            <div className="mt-3 flex items-center justify-between bg-slate-900 px-3 py-2 rounded-lg text-xs">
              <span className="text-slate-300 font-mono">{coalition.invite_code}</span>
              <button
                onClick={() => navigator.clipboard.writeText(`${window.location.origin}/?invite=${coalition.invite_code}`)}
                className="text-sky-400 hover:text-sky-300 flex items-center gap-1"
              >
                <Copy className="w-3.5 h-3.5" /> {t('copy_link')}
              </button>
            </div>
          </div>
        </div>
      ) : (
        <div className="space-y-5">
          <form onSubmit={handleCreate} className="space-y-2.5 p-3 rounded-xl bg-slate-800/60 border border-slate-700">
            <h3 className="text-xs font-bold text-slate-300 uppercase">{t('create_coalition')}</h3>
            <input
              type="text"
              maxLength={5}
              required
              value={tag}
              onChange={(e) => setTag(e.target.value)}
              placeholder={t('tag_placeholder')}
              className="w-full px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 text-xs text-white"
            />
            <input
              type="text"
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={t('coalition_name_placeholder')}
              className="w-full px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 text-xs text-white"
            />
            <button type="submit" className="w-full py-2 rounded-lg bg-sky-500 text-slate-950 font-bold text-xs">
              {t('found_btn')}
            </button>
          </form>

          <form onSubmit={handleJoin} className="space-y-2.5 p-3 rounded-xl bg-slate-800/60 border border-slate-700">
            <h3 className="text-xs font-bold text-slate-300 uppercase">{t('join_code_title')}</h3>
            <input
              type="text"
              required
              value={inviteCode}
              onChange={(e) => setInviteCode(e.target.value)}
              placeholder="Ex: KTS-1A2B"
              className="w-full px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 text-xs text-white"
            />
            <button type="submit" className="w-full py-2 rounded-lg bg-emerald-500 text-slate-950 font-bold text-xs">
              {t('join_btn')}
            </button>
          </form>
          {error && <p className="text-xs text-rose-400">{error}</p>}
        </div>
      )}
    </div>
  );
};
