import React, { useState } from 'react';
import { Crosshair, Radio, RefreshCw, ShieldAlert, X, Zap, Cog, Coins, ArrowRight } from 'lucide-react';
import { api } from '../services/api';
import { useI18n } from '../i18n';
import type { User } from '../types/game';

interface Props {
  user: User;
  onClose: () => void;
  onPurchased: () => void;
}

type Tab = 'supply' | 'credits' | 'ops';

const WAR_PACKS = [
  {
    id: 'energy_assaut',
    code: 'REQ-01',
    name: 'ASSAUT',
    price: '$1.99',
    energy: '150 EN',
    steel: '150 AC',
    pixels: '30 PX',
    featured: false,
    badge: null,
  },
  {
    id: 'energy_blitz',
    code: 'REQ-02',
    name: 'BLITZKRIEG',
    price: '$4.99',
    energy: '500 EN',
    steel: '500 AC',
    pixels: '100 PX',
    featured: true,
    badge: 'RECOMMANDE',
  },
  {
    id: 'energy_domination',
    code: 'REQ-03',
    name: 'DOMINATION',
    price: '$14.99',
    energy: '2 000 EN',
    steel: '2 000 AC',
    pixels: '400 PX',
    featured: false,
    badge: '+60% BONUS',
  },
];

const CREDIT_PACKS = [
  { id: 'pack_recrue', code: 'CR-200', name: 'DOTATION RECRUE', price: '$1.99', amount: '200 CR', bonus: null },
  { id: 'pack_commandant', code: 'CR-600', name: 'DOTATION COMMANDANT', price: '$4.99', amount: '600 CR', bonus: '+20% BONUS' },
  { id: 'pack_empereur', code: 'CR-2000', name: 'DOTATION EMPEREUR', price: '$14.99', amount: '2 000 CR', bonus: '+33% BONUS' },
];

export const ShopModal: React.FC<Props> = ({ user, onClose, onPurchased }) => {
  const { t } = useI18n();
  const [tab, setTab] = useState<Tab>('supply');
  const [loadingId, setLoadingId] = useState<string | null>(null);
  const [broadcastMsg, setBroadcastMsg] = useState('');
  const [error, setError] = useState('');

  const handleBuy = async (productId: string) => {
    setLoadingId(productId);
    setError('');
    try {
      const res = await api.checkout(productId);
      if (res.simulated) {
        onPurchased();
        onClose();
      } else {
        window.location.href = res.checkout_url;
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur paiement');
    } finally {
      setLoadingId(null);
    }
  };

  const handleConvertCoins = async (pack: 'small' | 'large') => {
    setLoadingId(`convert_${pack}`);
    setError('');
    try {
      await api.buyEnergyWithCoins(pack);
      onPurchased();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur conversion');
    } finally {
      setLoadingId(null);
    }
  };

  const handleResetCooldown = async (target: 'airdrop' | 'missile' | 'all') => {
    setLoadingId(`reset_${target}`);
    setError('');
    try {
      await api.resetCooldown(target);
      onPurchased();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur reset');
    } finally {
      setLoadingId(null);
    }
  };

  const handleBroadcast = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!broadcastMsg.trim()) return;
    setLoadingId('broadcast');
    setError('');
    try {
      await api.sendBroadcast(broadcastMsg);
      setBroadcastMsg('');
      onPurchased();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur annonce');
    } finally {
      setLoadingId(null);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 backdrop-blur-sm p-3 sm:p-4">
      <div className="w-full max-w-2xl bg-tactical-grid border border-cyan-500/40 clip-chamfer shadow-[0_0_50px_rgba(6,182,212,0.18)] overflow-hidden flex flex-col max-h-[92vh]">
        {/* Top Command Header */}
        <div className="px-5 py-3.5 border-b border-slate-800 bg-slate-950/90 flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="text-[10px] font-mono tracking-[0.25em] text-cyan-400 uppercase">
              {t('shop_sub')}
            </div>
            <div className="text-base font-black tracking-wider text-white uppercase">
              {t('shop_main_title')}
            </div>
          </div>

          <div className="flex items-center gap-3">
            <div className="flex items-center gap-3 px-3 py-1.5 bg-slate-900 border border-slate-700 clip-chamfer-sm font-mono text-xs">
              <span className="flex items-center gap-1 text-emerald-400 font-bold">
                <Zap className="w-3.5 h-3.5" /> {Math.floor(user.energy_balance)} EN
              </span>
              <span className="text-slate-600">|</span>
              <span className="flex items-center gap-1 text-cyan-400 font-bold">
                <Cog className="w-3.5 h-3.5" /> {Math.floor(user.steel_balance ?? 0)} AC
              </span>
              <span className="text-slate-600">|</span>
              <span className="flex items-center gap-1 text-amber-400 font-bold">
                <Coins className="w-3.5 h-3.5" /> {user.coins_balance} CR
              </span>
            </div>
            <button onClick={onClose} className="p-1.5 text-slate-400 hover:text-white border border-slate-800 hover:border-slate-600">
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Tactical Tabs */}
        <div className="grid grid-cols-3 border-b border-slate-800 bg-slate-950/70 font-mono text-xs">
          {[
            { id: 'supply' as const, label: t('tab_supply') },
            { id: 'credits' as const, label: t('tab_credits') },
            { id: 'ops' as const, label: t('tab_ops') },
          ].map((tb) => (
            <button
              key={tb.id}
              onClick={() => setTab(tb.id)}
              className={`py-2.5 px-2 font-bold tracking-wider transition border-b-2 ${
                tab === tb.id
                  ? 'border-cyan-400 text-cyan-300 bg-cyan-500/10'
                  : 'border-transparent text-slate-500 hover:text-slate-300'
              }`}
            >
              {tb.label}
            </button>
          ))}
        </div>

        {/* Body */}
        <div className="p-5 overflow-y-auto space-y-5">
          {tab === 'supply' && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
                {WAR_PACKS.map((p) => (
                  <div
                    key={p.id}
                    className={`relative p-4 clip-chamfer border flex flex-col justify-between transition ${
                      p.featured
                        ? 'bg-slate-900/95 border-amber-400 shadow-[0_0_25px_rgba(245,158,11,0.2)]'
                        : 'bg-slate-950/90 border-slate-700 hover:border-cyan-500/60'
                    }`}
                  >
                    {p.badge && (
                      <div
                        className={`text-[10px] font-mono font-black tracking-widest px-2 py-0.5 mb-2 inline-block w-fit ${
                          p.featured ? 'bg-amber-400 text-slate-950' : 'bg-cyan-500/20 text-cyan-300 border border-cyan-500/40'
                        }`}
                      >
                        {p.featured ? t('recommended') : p.badge}
                      </div>
                    )}
                    <div>
                      <div className="text-[10px] font-mono text-slate-500">{p.code}</div>
                      <div className="text-base font-black tracking-wider text-white">
                        {p.id === 'energy_assaut' ? t('pack_assaut') : p.id === 'energy_blitz' ? t('pack_blitz') : t('pack_domination')}
                      </div>
                      <div className="text-2xl font-black font-mono text-amber-400 mt-1">{p.price}</div>

                      <div className={`mt-3 p-2.5 border border-slate-800 space-y-1 font-mono text-xs ${p.featured ? 'bg-hazard-stripe' : 'bg-slate-900/70'}`}>
                        <div className="flex justify-between text-emerald-400 font-bold">
                          <span>{t('energy_label')}</span>
                          <span>+{p.energy}</span>
                        </div>
                        <div className="flex justify-between text-cyan-400 font-bold">
                          <span>{t('steel_label')}</span>
                          <span>+{p.steel}</span>
                        </div>
                        <div className="pt-1 border-t border-slate-800 flex justify-between text-slate-300 text-[11px]">
                          <span>{t('capacity_label')}</span>
                          <span>~{p.pixels}</span>
                        </div>
                      </div>
                    </div>

                    <button
                      onClick={() => handleBuy(p.id)}
                      disabled={loadingId !== null}
                      className={`mt-4 w-full py-2.5 clip-chamfer-sm font-mono font-black text-xs tracking-widest uppercase transition disabled:opacity-50 ${
                        p.featured
                          ? 'bg-amber-400 hover:bg-amber-300 text-slate-950'
                          : 'bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-400 text-cyan-200'
                      }`}
                    >
                      {loadingId === p.id ? t('processing') : t('deploy_btn')}
                    </button>
                  </div>
                ))}
              </div>

              {/* Quick CR -> EN conversion bar */}
              <div className="p-3.5 bg-slate-950/90 border border-slate-800 clip-chamfer-sm flex flex-col sm:flex-row items-center justify-between gap-2.5">
                <span className="text-[11px] font-mono uppercase tracking-wider text-slate-400">
                  {t('quick_convert')}
                </span>
                <div className="flex gap-2 w-full sm:w-auto">
                  <button
                    onClick={() => handleConvertCoins('small')}
                    disabled={loadingId !== null}
                    className="flex-1 sm:flex-initial px-3 py-1.5 bg-slate-900 hover:bg-slate-800 border border-slate-700 text-xs font-mono font-bold text-emerald-300 flex items-center justify-center gap-1.5 disabled:opacity-50"
                  >
                    25 CR <ArrowRight className="w-3 h-3" /> +50 EN
                  </button>
                  <button
                    onClick={() => handleConvertCoins('large')}
                    disabled={loadingId !== null}
                    className="flex-1 sm:flex-initial px-3 py-1.5 bg-slate-900 hover:bg-slate-800 border border-slate-700 text-xs font-mono font-bold text-emerald-300 flex items-center justify-center gap-1.5 disabled:opacity-50"
                  >
                    100 CR <ArrowRight className="w-3 h-3" /> +250 EN
                  </button>
                </div>
              </div>
            </>
          )}

          {tab === 'credits' && (
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
              {CREDIT_PACKS.map((p) => (
                <div key={p.id} className="p-4 bg-slate-950/90 border border-slate-700 hover:border-amber-400/70 clip-chamfer flex flex-col justify-between">
                  <div>
                    <div className="flex items-center justify-between">
                      <span className="text-[10px] font-mono text-slate-500">{p.code}</span>
                      {p.bonus && (
                        <span className="text-[10px] font-mono font-bold px-1.5 py-0.5 bg-amber-500/20 text-amber-300 border border-amber-500/40">
                          {p.bonus}
                        </span>
                      )}
                    </div>
                    <div className="text-sm font-black tracking-wider text-white mt-1">
                      {p.id === 'pack_recrue' ? t('pack_recrue_name') : p.id === 'pack_commandant' ? t('pack_commandant_name') : t('pack_empereur_name')}
                    </div>
                    <div className="text-2xl font-black font-mono text-amber-400 mt-2">{p.amount}</div>
                    <div className="text-xs font-mono text-slate-400 mt-0.5">{p.price}</div>
                  </div>
                  <button
                    onClick={() => handleBuy(p.id)}
                    disabled={loadingId !== null}
                    className="mt-4 w-full py-2.5 clip-chamfer-sm bg-amber-500 hover:bg-amber-400 text-slate-950 font-mono font-black text-xs tracking-widest uppercase disabled:opacity-50"
                  >
                    {loadingId === p.id ? t('processing') : t('buy')}
                  </button>
                </div>
              ))}
            </div>
          )}

          {tab === 'ops' && (
            <div className="space-y-5">
              <div>
                <div className="text-xs font-mono font-bold uppercase tracking-wider text-cyan-400 mb-2.5 flex items-center gap-1.5">
                  <RefreshCw className="w-3.5 h-3.5" /> {t('reset_cooldowns')}
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                  {[
                    { id: 'airdrop' as const, title: t('reset_airdrop'), cost: '50 CR', icon: <Crosshair className="w-4 h-4 text-sky-400" /> },
                    { id: 'missile' as const, title: t('reset_missile'), cost: '100 CR', icon: <ShieldAlert className="w-4 h-4 text-rose-400" /> },
                    { id: 'all' as const, title: t('reset_all'), cost: '130 CR', icon: <Zap className="w-4 h-4 text-amber-400" /> },
                  ].map((r) => (
                    <button
                      key={r.id}
                      onClick={() => handleResetCooldown(r.id)}
                      disabled={loadingId !== null}
                      className="p-3 bg-slate-950/90 hover:bg-slate-900 border border-slate-700 hover:border-cyan-400 clip-chamfer-sm flex items-center justify-between text-left disabled:opacity-50"
                    >
                      <div className="flex items-center gap-2">
                        {r.icon}
                        <div>
                          <div className="text-xs font-black text-white">{r.title}</div>
                          <div className="text-[11px] font-mono text-cyan-300">{r.cost}</div>
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              </div>

              <div className="p-4 bg-slate-950/90 border border-amber-500/40 clip-chamfer">
                <div className="text-xs font-mono font-bold uppercase tracking-wider text-amber-400 mb-2 flex items-center gap-1.5">
                  <Radio className="w-3.5 h-3.5" /> {t('radio_title')}
                </div>
                <form onSubmit={handleBroadcast} className="flex gap-2">
                  <input
                    type="text"
                    maxLength={120}
                    value={broadcastMsg}
                    onChange={(e) => setBroadcastMsg(e.target.value)}
                    placeholder={t('radio_placeholder')}
                    className="flex-1 px-3 py-2 bg-slate-900 border border-slate-700 text-xs font-mono text-white focus:outline-none focus:border-amber-400"
                  />
                  <button
                    type="submit"
                    disabled={loadingId !== null || !broadcastMsg.trim()}
                    className="px-4 py-2 clip-chamfer-sm bg-amber-400 hover:bg-amber-300 text-slate-950 font-mono font-black text-xs uppercase disabled:opacity-50"
                  >
                    {t('radio_send')}
                  </button>
                </form>
                {broadcastMsg.trim() && (
                  <div className="mt-2.5 px-3 py-1.5 bg-amber-400/95 text-slate-950 text-[11px] font-mono font-black">
                    {t('preview_prefix')} // {user.username} : {broadcastMsg}
                  </div>
                )}
              </div>
            </div>
          )}

          {error && (
            <div className="p-2.5 bg-rose-950/90 border border-rose-500/60 text-rose-200 text-xs font-mono">
              {t('error_prefix')} // {error}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
