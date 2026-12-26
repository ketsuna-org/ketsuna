import React from 'react';
import { Building2, Factory, Pickaxe, Shield, ShieldAlert, Radio, Anchor, ArrowUpCircle, ShieldCheck, Swords, X, Zap } from 'lucide-react';
import type { Army, Cell } from '../types/game';

interface Props {
  x: number;
  y: number;
  cell: Cell;
  army?: Army | null;
  isOrdering?: boolean;
  onSelectArmy?: (id: string) => void;
  onClose: () => void;
  onBuild: (building: string) => void;
  onUpgrade: (instantCoins: boolean) => void;
  onRecruit: (unitType: string, instantCoins: boolean) => void;
  onShieldCity: () => void;
  onForcedMarch: () => void;
}

const BUILDINGS = [
  { id: 'city', name: 'Ville', cost: '20 EN 40 AC', icon: <Building2 className="w-3.5 h-3.5 text-cyan-400" /> },
  { id: 'barracks', name: 'Caserne', cost: '15 EN 30 AC', icon: <Factory className="w-3.5 h-3.5 text-amber-400" /> },
  { id: 'mine', name: 'Mine', cost: '10 EN 20 AC', icon: <Pickaxe className="w-3.5 h-3.5 text-orange-400" /> },
  { id: 'bunker', name: 'Bunker', cost: '15 EN 20 AC', icon: <Shield className="w-3.5 h-3.5 text-slate-200" /> },
  { id: 'fortress', name: 'Forteresse', cost: '30 EN 60 AC', icon: <ShieldAlert className="w-3.5 h-3.5 text-rose-400" /> },
  { id: 'dca', name: 'DCA', cost: '20 EN 50 AC', icon: <Radio className="w-3.5 h-3.5 text-sky-400" /> },
  { id: 'port', name: 'Chantier Naval', cost: '20 EN 45 AC', icon: <Anchor className="w-3.5 h-3.5 text-cyan-400" /> },
];

export const TacticalPanel: React.FC<Props> = ({
  x,
  y,
  cell,
  army,
  isOrdering,
  onSelectArmy,
  onClose,
  onBuild,
  onUpgrade,
  onRecruit,
  onShieldCity,
  onForcedMarch,
}) => {
  return (
    <div className="fixed left-3 top-20 z-30 w-64 bg-tactical-grid backdrop-blur-md border border-cyan-500/50 clip-chamfer p-3.5 shadow-[0_0_25px_rgba(6,182,212,0.2)] text-xs font-mono">
      <div className="flex items-center justify-between mb-2.5">
        <span className="font-black text-cyan-300 tracking-wide">
          SECTEUR ({x}, {y})
        </span>
        <button onClick={onClose} className="text-slate-400 hover:text-white"><X className="w-4 h-4" /></button>
      </div>

      {army && (
        <div className="mb-3 p-2.5 rounded-xl bg-amber-500/10 border border-amber-500/40 space-y-2">
          <div className="flex items-center justify-between font-bold text-amber-300">
            <span className="flex items-center gap-1"><Swords className="w-3.5 h-3.5" /> {army.unit_type.toUpperCase()}</span>
            <span>{army.hp}/{army.max_hp} PV</span>
          </div>
          <p className="text-[11px] text-slate-300">Cliquez sur une case de la carte pour envoyer cette armée.</p>
          <button
            onClick={() => onSelectArmy?.(army.id)}
            className={`w-full py-1.5 rounded-lg font-bold flex items-center justify-center gap-1 ${
              isOrdering
                ? 'bg-cyan-400 text-slate-950'
                : 'bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-400 text-cyan-200'
            }`}
          >
            {isOrdering ? 'CLIQUEZ SUR LA DESTINATION...' : 'DONNER ORDRE DE MARCHE'}
          </button>
          <button
            onClick={onForcedMarch}
            className="w-full py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold flex items-center justify-center gap-1"
          >
            <Zap className="w-3.5 h-3.5" /> Marche Forcée x2 (15 CR)
          </button>
        </div>
      )}

      {!cell.building && (
        <div className="space-y-1.5">
          <p className="text-[11px] font-bold uppercase text-slate-400 mb-1">Construire</p>
          {BUILDINGS.map((b) => (
            <button
              key={b.id}
              onClick={() => onBuild(b.id)}
              className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-700/80 text-slate-200"
            >
              <span className="flex items-center gap-1.5 font-semibold">{b.icon} {b.name}</span>
              <span className="text-[10px] text-cyan-300 font-mono">{b.cost}</span>
            </button>
          ))}
        </div>
      )}

      {cell.building && (
        <div className="space-y-2">
          <div className="p-2 rounded-lg bg-slate-900 border border-slate-700 flex items-center justify-between">
            <span className="font-bold text-white uppercase">{cell.building}</span>
            <span className="text-cyan-400 font-mono">Niv. {cell.building_level ?? 1}/3 • {cell.hp} PV</span>
          </div>

          {(cell.building_level ?? 1) < 3 && (
            <div className="grid grid-cols-2 gap-1.5">
              <button
                onClick={() => onUpgrade(false)}
                className="py-1.5 px-2 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-500/40 text-cyan-300 font-bold flex items-center justify-center gap-1"
              >
                <ArrowUpCircle className="w-3.5 h-3.5" /> Niv.+1
              </button>
              <button
                onClick={() => onUpgrade(true)}
                className="py-1.5 px-2 rounded-lg bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-amber-300 font-bold"
              >
                {(cell.building_level ?? 1) === 1 ? '15 CR' : '30 CR'}
              </button>
            </div>
          )}

          {(cell.is_capital || cell.building === 'city') && (
            <button
              onClick={onShieldCity}
              className="w-full py-1.5 rounded-lg bg-sky-500/20 hover:bg-sky-500/30 border border-sky-500/40 text-sky-300 font-bold flex items-center justify-center gap-1"
            >
              <ShieldCheck className="w-3.5 h-3.5" /> Bouclier 2h (25 CR)
            </button>
          )}

          {cell.building === 'port' && (
            <div className="space-y-1.5 pt-1 border-t border-slate-800">
              <p className="text-[11px] font-bold uppercase text-cyan-400">Recruter Flotte</p>
              <div className="flex gap-1">
                <button onClick={() => onRecruit('frigate', false)} className="flex-1 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold">
                  Frégate (15 EN 25 AC)
                </button>
                <button onClick={() => onRecruit('frigate', true)} className="px-2 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 font-bold">
                  15 CR
                </button>
              </div>
              <div className="flex gap-1">
                <button onClick={() => onRecruit('transport', false)} className="flex-1 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold">
                  Assaut Amphibie (20 EN 35 AC)
                </button>
                <button onClick={() => onRecruit('transport', true)} className="px-2 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 font-bold">
                  20 CR
                </button>
              </div>
              <div className="flex gap-1">
                <button onClick={() => onRecruit('battleship', false)} className="flex-1 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold">
                  Cuirassé (Niv.2)
                </button>
                <button onClick={() => onRecruit('battleship', true)} className="px-2 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 font-bold">
                  35 CR
                </button>
              </div>
            </div>
          )}

          {cell.building === 'barracks' && (
            <div className="space-y-1.5 pt-1 border-t border-slate-800">
              <p className="text-[11px] font-bold uppercase text-slate-400">Recruter Armée</p>
              <div className="flex gap-1">
                <button onClick={() => onRecruit('infantry', false)} className="flex-1 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold">
                  Infanterie (10 EN 20 AC)
                </button>
                <button onClick={() => onRecruit('infantry', true)} className="px-2 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 font-bold">
                  10 CR
                </button>
              </div>
              <div className="flex gap-1">
                <button onClick={() => onRecruit('tank', false)} className="flex-1 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold">
                  Blindé (Niv.2)
                </button>
                <button onClick={() => onRecruit('tank', true)} className="px-2 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 font-bold">
                  25 CR
                </button>
              </div>
              <div className="flex gap-1">
                <button onClick={() => onRecruit('artillery', false)} className="flex-1 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold">
                  Artillerie (Niv.3)
                </button>
                <button onClick={() => onRecruit('artillery', true)} className="px-2 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 font-bold">
                  40 CR
                </button>
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
