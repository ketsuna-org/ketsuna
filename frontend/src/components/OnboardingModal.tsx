import React, { useEffect, useState } from 'react';
import { Shield, Swords } from 'lucide-react';
import { api, setToken } from '../services/api';
import type { User } from '../types/game';

interface Props {
  onSuccess: (user: User) => void;
}

const COLORS = ['#ef4444', '#3b82f6', '#10b981', '#f59e0b', '#a855f7', '#ec4899', '#06b6d4', '#84cc16'];

export const OnboardingModal: React.FC<Props> = ({ onSuccess }) => {
  const [username, setUsername] = useState('');
  const [color, setColor] = useState(COLORS[0]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [inviteCode, setInviteCode] = useState<string | null>(null);

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const code = params.get('invite');
    if (code) {
      localStorage.setItem('ketsuna_invite_code', code);
      setInviteCode(code);
    }
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      const res = await api.guestLogin(username, color, 'dev-bypass');
      setToken(res.token);
      onSuccess(res.user);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur de connexion');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/90 backdrop-blur-sm p-4 font-mono">
      <div className="w-full max-w-md bg-tactical-grid border border-cyan-500/50 clip-chamfer p-6 shadow-[0_0_50px_rgba(6,182,212,0.2)]">
        <div className="flex items-center gap-3 mb-2">
          <div className="p-2.5 clip-chamfer-sm bg-amber-400/20 border border-amber-400/40 text-amber-400">
            <Swords className="w-6 h-6" />
          </div>
          <div>
            <div className="text-[10px] tracking-[0.25em] text-cyan-400 uppercase">INITIALISATION // SECTEUR</div>
            <h1 className="text-xl font-black tracking-wider text-white">KETSUNA WAR ROOM</h1>
          </div>
        </div>

        <div className="my-4 p-3 clip-chamfer-sm bg-emerald-500/10 border border-emerald-500/40 flex items-center gap-2.5 text-xs text-emerald-300">
          <Shield className="w-4 h-4 shrink-0" />
          <span>25 EN (5 PIXELS) + CAPITALE PROTEGEE 2H DES LE DEPLOIEMENT.</span>
        </div>

        {inviteCode && (
          <div className="mb-4 p-2.5 rounded-xl bg-sky-500/10 border border-sky-500/30 text-xs text-sky-300 font-semibold text-center">
            Invitation Coalition détectée : <span className="font-mono text-white">{inviteCode}</span>
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <label className="block text-xs font-semibold text-slate-300 mb-1.5">
              Pseudo de Commandant
            </label>
            <input
              type="text"
              required
              minLength={2}
              maxLength={20}
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="Ex: Napoléon42"
              className="w-full px-3.5 py-2.5 rounded-xl bg-slate-800 border border-slate-700 text-white focus:outline-none focus:border-amber-400"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-slate-300 mb-1.5">
              Couleur de votre Empire
            </label>
            <div className="flex flex-wrap gap-2">
              {COLORS.map((c) => (
                <button
                  type="button"
                  key={c}
                  onClick={() => setColor(c)}
                  className={`w-8 h-8 rounded-lg transition-transform ${
                    color === c ? 'ring-2 ring-white scale-110' : 'opacity-75 hover:opacity-100'
                  }`}
                  style={{ backgroundColor: c }}
                />
              ))}
            </div>
          </div>

          {error && <p className="text-xs text-rose-400 font-medium">{error}</p>}

          <button
            type="submit"
            disabled={loading}
            className="w-full py-3 rounded-xl bg-amber-500 hover:bg-amber-400 text-slate-950 font-black tracking-wide transition disabled:opacity-50"
          >
            {loading ? 'Déploiement...' : 'ENTRER EN GUERRE (10s)'}
          </button>
        </form>
      </div>
    </div>
  );
};
