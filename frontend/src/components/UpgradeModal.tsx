import React, { useState } from 'react';
import { UserPlus, X } from 'lucide-react';
import { api } from '../services/api';
import type { User } from '../types/game';

interface Props {
  onClose: () => void;
  onUpgraded: (user: User) => void;
}

export const UpgradeModal: React.FC<Props> = ({ onClose, onUpgraded }) => {
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError('');
    try {
      const updated = await api.upgradeAccount(email, password, 'email');
      onUpgraded(updated);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 backdrop-blur-sm p-4 font-mono">
      <div className="w-full max-w-md bg-tactical-grid border border-cyan-500/50 clip-chamfer p-5 shadow-2xl">
        <div className="flex items-center justify-between mb-3 pb-2 border-b border-slate-800">
          <h2 className="text-sm font-black tracking-wider uppercase text-cyan-300 flex items-center gap-2">
            <UserPlus className="w-4 h-4 text-cyan-400" /> SAUVEGARDER EMPIRE
          </h2>
          <button onClick={onClose} className="text-slate-400 hover:text-white"><X className="w-5 h-5" /></button>
        </div>
        <p className="text-xs text-slate-300 mb-4">
          Liez un email pour débloquer la Boutique Stripe, les Coalitions et conserver votre historique inter-saisons.
        </p>

        <form onSubmit={handleSubmit} className="space-y-3">
          <input
            type="email"
            required
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            placeholder="commandant@ketsuna.com"
            className="w-full px-3 py-2 rounded-xl bg-slate-800 border border-slate-700 text-white text-sm"
          />
          <input
            type="password"
            required
            minLength={6}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="Mot de passe (min 6 caractères)"
            className="w-full px-3 py-2 rounded-xl bg-slate-800 border border-slate-700 text-white text-sm"
          />
          {error && <p className="text-xs text-rose-400">{error}</p>}
          <button
            type="submit"
            disabled={loading}
            className="w-full py-2.5 rounded-xl bg-sky-500 hover:bg-sky-400 text-slate-950 font-black text-sm"
          >
            {loading ? 'Enregistrement...' : 'ACTIVER MON COMPTE'}
          </button>
        </form>
      </div>
    </div>
  );
};
