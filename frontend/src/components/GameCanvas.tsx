import React, { useEffect, useRef, useState } from 'react';
import { Crosshair } from 'lucide-react';
import type { Army, Cell, GoldenPixel, OwnerMeta, StrategicNode, ToolType } from '../types/game';

export interface FxWave {
  id: number;
  kind: string;
  x: number;
  y: number;
  createdAt: number;
}

interface Props {
  width: number;
  height: number;
  cells: Cell[];
  nodes: StrategicNode[];
  armies: Army[];
  goldenPixels: GoldenPixel[];
  owners: Record<string, OwnerMeta>;
  fxWaves: FxWave[];
  activeTool: ToolType;
  paintMode: boolean;
  selectedArmyId?: string | null;
  userId?: string;
  capitalX?: number | null;
  capitalY?: number | null;
  onCellClick: (x: number, y: number, isPaintDrag?: boolean) => void;
}

export const GameCanvas: React.FC<Props> = ({
  width,
  height,
  cells,
  nodes,
  armies,
  goldenPixels,
  owners,
  fxWaves,
  activeTool,
  paintMode,
  selectedArmyId,
  userId,
  capitalX,
  capitalY,
  onCellClick,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const offscreenRef = useRef<HTMLCanvasElement | null>(null);
  const miniMapRef = useRef<HTMLCanvasElement | null>(null);

  const [cam, setCam] = useState({ x: 0, y: 0, zoom: 6 });
  const [hoverCell, setHoverCell] = useState<{ x: number; y: number } | null>(null);
  const [tick, setTick] = useState(0);

  const dragRef = useRef<{
    active: boolean;
    painting: boolean;
    sx: number;
    sy: number;
    cx: number;
    cy: number;
    moved: boolean;
    lastPainted: string;
  }>({
    active: false,
    painting: false,
    sx: 0,
    sy: 0,
    cx: 0,
    cy: 0,
    moved: false,
    lastPainted: '',
  });
  const [selectedGolden, setSelectedGolden] = useState<GoldenPixel | null>(null);

  // Center camera on capital (if available) or full map
  useEffect(() => {
    const el = canvasRef.current;
    if (!el) return;
    if (capitalX != null && capitalY != null) {
      const z = 20;
      setCam({
        x: el.clientWidth / 2 - (capitalX + 0.5) * z,
        y: el.clientHeight / 2 - (capitalY + 0.5) * z,
        zoom: z,
      });
    } else {
      const z = Math.max(4, Math.min(el.clientWidth / width, el.clientHeight / height) * 0.85);
      setCam({
        x: (el.clientWidth - width * z) / 2,
        y: (el.clientHeight - height * z) / 2,
        zoom: z,
      });
    }
  }, [width, height, capitalX, capitalY]);

  // Animate FX waves while active
  useEffect(() => {
    if (fxWaves.length === 0) return;
    let raf = 0;
    const step = () => {
      setTick((t) => t + 1);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [fxWaves.length]);

  // Update offscreen pixel buffer whenever cells change
  useEffect(() => {
    if (!offscreenRef.current) {
      offscreenRef.current = document.createElement('canvas');
    }
    const off = offscreenRef.current;
    off.width = width;
    off.height = height;
    const ctx = off.getContext('2d');
    if (!ctx) return;

    const img = ctx.createImageData(width, height);
    const data = img.data;
    for (let i = 0; i < cells.length; i++) {
      const hex = cells[i].color || '#0f172a';
      const r = parseInt(hex.slice(1, 3), 16) || 15;
      const g = parseInt(hex.slice(3, 5), 16) || 23;
      const b = parseInt(hex.slice(5, 7), 16) || 42;
      const idx = i * 4;
      data[idx] = r;
      data[idx + 1] = g;
      data[idx + 2] = b;
      data[idx + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);
  }, [cells, width, height]);

  // Main render loop
  useEffect(() => {
    const canvas = canvasRef.current;
    const off = offscreenRef.current;
    if (!canvas || !off) return;

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    canvas.width = canvas.clientWidth;
    canvas.height = canvas.clientHeight;

    ctx.fillStyle = '#020617';
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    ctx.save();
    ctx.translate(cam.x, cam.y);
    ctx.scale(cam.zoom, cam.zoom);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(off, 0, 0);

    // Subtle grid lines when zoomed in
    if (cam.zoom >= 8) {
      ctx.strokeStyle = 'rgba(255,255,255,0.06)';
      ctx.lineWidth = 1 / cam.zoom;
      for (let x = 0; x <= width; x++) {
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, height);
        ctx.stroke();
      }
      for (let y = 0; y <= height; y++) {
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(width, y);
        ctx.stroke();
      }
    }

    // Political borders between different empires
    if (cam.zoom >= 5) {
      ctx.strokeStyle = 'rgba(2, 6, 23, 0.75)';
      ctx.lineWidth = 1.5 / cam.zoom;
      ctx.beginPath();
      for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
          const owner = cells[y * width + x]?.owner_id;
          if (!owner) continue;
          if (x + 1 < width && cells[y * width + x + 1]?.owner_id !== owner) {
            ctx.moveTo(x + 1, y);
            ctx.lineTo(x + 1, y + 1);
          }
          if (y + 1 < height && cells[(y + 1) * width + x]?.owner_id !== owner) {
            ctx.moveTo(x, y + 1);
            ctx.lineTo(x + 1, y + 1);
          }
        }
      }
      ctx.stroke();
    }

    // Strategic Nodes (Cities & Mines)
    for (const node of nodes) {
      ctx.fillStyle = node.node_type === 'city' ? '#38bdf8' : '#f59e0b';
      ctx.fillRect(node.x + 0.15, node.y + 0.15, 0.7, 0.7);
      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = 0.12;
      ctx.strokeRect(node.x + 0.15, node.y + 0.15, 0.7, 0.7);
    }

    // Bunkers & Capitals & VIP Golden Pixels + Centroids for Empire Names
    const centroids: Record<string, { sx: number; sy: number; count: number }> = {};
    for (let i = 0; i < cells.length; i++) {
      const c = cells[i];
      const x = i % width;
      const y = Math.floor(i / width);

      if (c.owner_id) {
        const entry = centroids[c.owner_id] || { sx: 0, sy: 0, count: 0 };
        entry.sx += x + 0.5;
        entry.sy += y + 0.5;
        entry.count += 1;
        centroids[c.owner_id] = entry;
      }

      if (!c.is_bunker && !c.is_capital && !c.is_vip && !c.building && !c.shielded) continue;

      const drawBadge = (strokeColor: string) => {
        ctx.fillStyle = 'rgba(2, 6, 23, 0.9)';
        ctx.fillRect(x + 0.08, y + 0.08, 0.84, 0.84);
        ctx.strokeStyle = strokeColor;
        ctx.lineWidth = Math.max(0.1, 1.5 / cam.zoom);
        ctx.strokeRect(x + 0.08, y + 0.08, 0.84, 0.84);
      };

      if (c.building === 'fortress') {
        drawBadge('#f43f5e');
        ctx.strokeStyle = '#fbbf24';
        ctx.lineWidth = Math.max(0.06, 0.9 / cam.zoom);
        ctx.strokeRect(x + 0.16, y + 0.16, 0.68, 0.68);
        // Vector citadel battlements
        ctx.fillStyle = '#f43f5e';
        ctx.fillRect(x + 0.24, y + 0.36, 0.52, 0.42);
        ctx.fillRect(x + 0.24, y + 0.24, 0.12, 0.12);
        ctx.fillRect(x + 0.44, y + 0.24, 0.12, 0.12);
        ctx.fillRect(x + 0.64, y + 0.24, 0.12, 0.12);
        const maxHp = (c.building_level ?? 1) === 1 ? 6 : (c.building_level ?? 1) === 2 ? 10 : 15;
        ctx.fillStyle = '#0f172a';
        ctx.fillRect(x + 0.12, y + 0.84, 0.76, 0.1);
        ctx.fillStyle = '#f43f5e';
        ctx.fillRect(x + 0.12, y + 0.84, 0.76 * Math.min(1, c.hp / maxHp), 0.1);
      } else if (c.is_bunker || c.building === 'bunker') {
        drawBadge('#e2e8f0');
        // Vector shield
        ctx.fillStyle = '#e2e8f0';
        ctx.beginPath();
        ctx.moveTo(x + 0.5, y + 0.2);
        ctx.lineTo(x + 0.78, y + 0.32);
        ctx.lineTo(x + 0.72, y + 0.65);
        ctx.lineTo(x + 0.5, y + 0.82);
        ctx.lineTo(x + 0.28, y + 0.65);
        ctx.lineTo(x + 0.22, y + 0.32);
        ctx.closePath();
        ctx.fill();
        // HP bar
        const maxHp = (c.building_level ?? 1) === 1 ? 3 : (c.building_level ?? 1) === 2 ? 5 : 8;
        ctx.fillStyle = '#0f172a';
        ctx.fillRect(x + 0.12, y + 0.84, 0.76, 0.1);
        ctx.fillStyle = '#38bdf8';
        ctx.fillRect(x + 0.12, y + 0.84, 0.76 * Math.min(1, c.hp / maxHp), 0.1);
      }

      if (c.building === 'city') {
        drawBadge('#22d3ee');
        // Vector 3-tower skyline
        ctx.fillStyle = '#22d3ee';
        ctx.fillRect(x + 0.18, y + 0.42, 0.16, 0.38);
        ctx.fillStyle = '#f8fafc';
        ctx.fillRect(x + 0.4, y + 0.2, 0.2, 0.6);
        ctx.fillStyle = '#22d3ee';
        ctx.fillRect(x + 0.66, y + 0.34, 0.16, 0.46);
        if (cam.zoom >= 14) {
          ctx.fillStyle = '#22d3ee';
          ctx.font = `bold ${Math.max(0.28, 3.2 / cam.zoom)}px sans-serif`;
          ctx.textAlign = 'center';
          ctx.fillText('VILLE', x + 0.5, y - 0.12);
        }
      } else if (c.building === 'barracks') {
        drawBadge('#f59e0b');
        // Vector double chevron
        ctx.strokeStyle = '#fbbf24';
        ctx.lineWidth = 0.1;
        ctx.beginPath();
        ctx.moveTo(x + 0.25, y + 0.48);
        ctx.lineTo(x + 0.5, y + 0.26);
        ctx.lineTo(x + 0.75, y + 0.48);
        ctx.moveTo(x + 0.25, y + 0.72);
        ctx.lineTo(x + 0.5, y + 0.5);
        ctx.lineTo(x + 0.75, y + 0.72);
        ctx.stroke();
      } else if (c.building === 'mine') {
        drawBadge('#fb923c');
        // Vector ore crystal
        ctx.fillStyle = '#fb923c';
        ctx.beginPath();
        ctx.moveTo(x + 0.5, y + 0.18);
        ctx.lineTo(x + 0.78, y + 0.45);
        ctx.lineTo(x + 0.65, y + 0.8);
        ctx.lineTo(x + 0.35, y + 0.8);
        ctx.lineTo(x + 0.22, y + 0.45);
        ctx.closePath();
        ctx.fill();
      } else if (c.building === 'dca') {
        const rad = (c.building_level ?? 1) === 1 ? 3 : (c.building_level ?? 1) === 2 ? 4 : 6;
        ctx.save();
        ctx.strokeStyle = 'rgba(34, 211, 238, 0.32)';
        ctx.lineWidth = 0.08;
        ctx.setLineDash([0.3, 0.2]);
        ctx.beginPath();
        ctx.arc(x + 0.5, y + 0.5, rad, 0, Math.PI * 2);
        ctx.stroke();
        ctx.restore();

        drawBadge('#38bdf8');
        // Vector radar dish
        ctx.strokeStyle = '#38bdf8';
        ctx.lineWidth = 0.1;
        ctx.beginPath();
        ctx.arc(x + 0.5, y + 0.55, 0.24, Math.PI, 0);
        ctx.moveTo(x + 0.5, y + 0.55);
        ctx.lineTo(x + 0.5, y + 0.8);
        ctx.stroke();
      }

      if (c.building && (c.building_level ?? 0) > 0 && cam.zoom >= 10) {
        const roman = c.building_level === 1 ? 'I' : c.building_level === 2 ? 'II' : 'III';
        ctx.fillStyle = '#f8fafc';
        ctx.font = `bold ${Math.max(0.24, 2.8 / cam.zoom)}px monospace`;
        ctx.textAlign = 'right';
        ctx.fillText(roman, x + 0.9, y + 0.28);
      }

      if (c.is_capital) {
        const capColor = c.owner_id === userId ? '#22c55e' : '#f8fafc';
        ctx.strokeStyle = capColor;
        ctx.lineWidth = Math.max(0.12, 1.8 / cam.zoom);
        ctx.strokeRect(x - 0.1, y - 0.1, 1.2, 1.2);
        // Vector 3-point crown
        ctx.fillStyle = c.owner_id === userId ? '#4ade80' : '#fbbf24';
        ctx.beginPath();
        ctx.moveTo(x + 0.2, y + 0.72);
        ctx.lineTo(x + 0.2, y + 0.34);
        ctx.lineTo(x + 0.36, y + 0.52);
        ctx.lineTo(x + 0.5, y + 0.25);
        ctx.lineTo(x + 0.64, y + 0.52);
        ctx.lineTo(x + 0.8, y + 0.34);
        ctx.lineTo(x + 0.8, y + 0.72);
        ctx.closePath();
        ctx.fill();
      }

      if (c.is_vip) {
        ctx.strokeStyle = '#fde047';
        ctx.lineWidth = 0.2;
        ctx.strokeRect(x, y, 1, 1);
      }

      if (c.shielded) {
        ctx.strokeStyle = '#22d3ee';
        ctx.lineWidth = 0.14;
        ctx.beginPath();
        ctx.arc(x + 0.5, y + 0.5, 0.58, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // Armies & movement order arrows
    for (const army of armies) {
      if (army.target_x != null && army.target_y != null) {
        ctx.save();
        ctx.strokeStyle = army.id === selectedArmyId ? '#22d3ee' : '#f8fafc';
        ctx.lineWidth = Math.max(0.14, 1.8 / cam.zoom);
        ctx.setLineDash([0.3, 0.2]);
        ctx.beginPath();
        ctx.moveTo(army.x + 0.5, army.y + 0.5);
        ctx.lineTo(army.target_x + 0.5, army.target_y + 0.5);
        ctx.stroke();
        ctx.restore();

        // Target marker
        ctx.strokeStyle = '#22d3ee';
        ctx.lineWidth = Math.max(0.1, 1.4 / cam.zoom);
        ctx.strokeRect(army.target_x + 0.15, army.target_y + 0.15, 0.7, 0.7);
      }

      // High-contrast dark halo so army is always visible on its own territory
      ctx.fillStyle = 'rgba(2, 6, 23, 0.95)';
      ctx.beginPath();
      ctx.arc(army.x + 0.5, army.y + 0.5, 0.46, 0, Math.PI * 2);
      ctx.fill();

      ctx.fillStyle = army.color;
      ctx.beginPath();
      ctx.arc(army.x + 0.5, army.y + 0.5, 0.34, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = army.id === selectedArmyId ? '#22d3ee' : '#ffffff';
      ctx.lineWidth = Math.max(0.12, 1.8 / cam.zoom);
      ctx.stroke();

      // Unit letter (I / T / A)
      ctx.fillStyle = '#ffffff';
      ctx.font = `bold ${Math.max(0.32, 4 / cam.zoom)}px monospace`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      const letter = army.unit_type === 'tank' ? 'T' : army.unit_type === 'artillery' ? 'A' : 'I';
      ctx.fillText(letter, army.x + 0.5, army.y + 0.52);

      // Mini HP bar
      const hpRatio = Math.max(0, army.hp / army.max_hp);
      ctx.fillStyle = '#0f172a';
      ctx.fillRect(army.x + 0.1, army.y - 0.18, 0.8, 0.12);
      ctx.fillStyle = hpRatio > 0.5 ? '#22c55e' : '#f43f5e';
      ctx.fillRect(army.x + 0.1, army.y - 0.18, 0.8 * hpRatio, 0.12);
    }

    // Highlight conquerable adjacent cells when zoomed in with pixel tool
    if (userId && activeTool === 'pixel' && cam.zoom >= 10) {
      ctx.fillStyle = 'rgba(56, 189, 248, 0.14)';
      ctx.strokeStyle = 'rgba(56, 189, 248, 0.4)';
      ctx.lineWidth = 0.08;
      const seen = new Set<number>();
      for (let i = 0; i < cells.length; i++) {
        if (cells[i].owner_id !== userId) continue;
        const x = i % width;
        const y = Math.floor(i / width);
        for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) {
          const nx = x + dx;
          const ny = y + dy;
          if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
          const ni = ny * width + nx;
          if (cells[ni]?.owner_id === userId || seen.has(ni)) continue;
          seen.add(ni);
          ctx.fillRect(nx + 0.08, ny + 0.08, 0.84, 0.84);
          ctx.strokeRect(nx + 0.08, ny + 0.08, 0.84, 0.84);
        }
      }
    }

    // Hover tactical cursor
    if (hoverCell) {
      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = 2 / cam.zoom;
      ctx.strokeRect(hoverCell.x, hoverCell.y, 1, 1);
    }

    // FX Waves (encirclements & missiles)
    const now = Date.now();
    for (const fx of fxWaves) {
      const age = (now - fx.createdAt) / 1000;
      if (age > 1.2) continue;
      const radius = 0.5 + age * (fx.kind === 'missile' ? 6 : 4);
      ctx.strokeStyle = fx.kind === 'missile' ? `rgba(244, 63, 94, ${1 - age / 1.2})` : `rgba(251, 191, 36, ${1 - age / 1.2})`;
      ctx.lineWidth = 3 / cam.zoom;
      ctx.beginPath();
      ctx.arc(fx.x + 0.5, fx.y + 0.5, radius, 0, Math.PI * 2);
      ctx.stroke();
    }

    // Empire names on territory (>= 8 cells)
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    const fontSize = Math.max(1.2, 12 / cam.zoom);
    ctx.font = `bold ${fontSize}px sans-serif`;
    for (const [uid, c] of Object.entries(centroids)) {
      if (c.count < 8) continue;
      const meta = owners[uid];
      if (!meta) continue;
      const cx = c.sx / c.count;
      const cy = c.sy / c.count;
      ctx.lineWidth = fontSize * 0.22;
      ctx.strokeStyle = 'rgba(2, 6, 23, 0.9)';
      ctx.strokeText(meta.username, cx, cy);
      ctx.fillStyle = '#f8fafc';
      ctx.fillText(meta.username, cx, cy);
    }

    ctx.restore();

    // Render Mini-Map
    const mini = miniMapRef.current;
    if (mini) {
      const mctx = mini.getContext('2d');
      if (mctx) {
        mctx.imageSmoothingEnabled = false;
        mctx.clearRect(0, 0, mini.width, mini.height);
        mctx.drawImage(off, 0, 0, mini.width, mini.height);

        const sx = mini.width / width;
        const sy = mini.height / height;
        for (let i = 0; i < cells.length; i++) {
          const c = cells[i];
          if (!c.is_capital && c.building !== 'city') continue;
          const cx = (i % width) * sx;
          const cy = Math.floor(i / width) * sy;
          mctx.fillStyle = c.is_capital ? (c.owner_id === userId ? '#4ade80' : '#ffffff') : '#22d3ee';
          mctx.fillRect(cx - 1, cy - 1, 3, 3);
        }

        const vx = (-cam.x / cam.zoom) * sx;
        const vy = (-cam.y / cam.zoom) * sy;
        const vw = (canvas.width / cam.zoom) * sx;
        const vh = (canvas.height / cam.zoom) * sy;
        mctx.strokeStyle = '#ffffff';
        mctx.lineWidth = 1.5;
        mctx.strokeRect(vx, vy, vw, vh);
      }
    }
  }, [cam, cells, nodes, armies, selectedArmyId, width, height, userId, activeTool, hoverCell, owners, fxWaves, tick]);

  // Native non-passive wheel & gesture listeners to block browser page zoom
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const rect = canvas.getBoundingClientRect();
      const mx = e.clientX - rect.left;
      const my = e.clientY - rect.top;
      const factor = e.deltaY < 0 ? 1.15 : 0.87;
      setCam((prev) => {
        const newZoom = Math.max(2, Math.min(40, prev.zoom * factor));
        const scale = newZoom / prev.zoom;
        return {
          x: mx - (mx - prev.x) * scale,
          y: my - (my - prev.y) * scale,
          zoom: newZoom,
        };
      });
    };

    const preventGesture = (e: Event) => e.preventDefault();
    const onResize = () => setCam((prev) => ({ ...prev }));
    const resetDrag = () => {
      dragRef.current.active = false;
      dragRef.current.painting = false;
    };

    canvas.addEventListener('wheel', onWheel, { passive: false });
    window.addEventListener('gesturestart', preventGesture);
    window.addEventListener('gesturechange', preventGesture);
    window.addEventListener('resize', onResize);
    window.addEventListener('pointerup', resetDrag);
    window.addEventListener('pointercancel', resetDrag);

    return () => {
      canvas.removeEventListener('wheel', onWheel);
      window.removeEventListener('gesturestart', preventGesture);
      window.removeEventListener('gesturechange', preventGesture);
      window.removeEventListener('resize', onResize);
      window.removeEventListener('pointerup', resetDrag);
      window.removeEventListener('pointercancel', resetDrag);
    };
  }, []);

  const zoomBy = (factor: number) => {
    const el = canvasRef.current;
    if (!el) return;
    const mx = el.clientWidth / 2;
    const my = el.clientHeight / 2;
    setCam((prev) => {
      const newZoom = Math.max(2, Math.min(40, prev.zoom * factor));
      const scale = newZoom / prev.zoom;
      return {
        x: mx - (mx - prev.x) * scale,
        y: my - (my - prev.y) * scale,
        zoom: newZoom,
      };
    });
  };

  const recenter = () => {
    const el = canvasRef.current;
    if (!el) return;
    let tx = capitalX;
    let ty = capitalY;
    if ((tx == null || ty == null) && userId) {
      const idx = cells.findIndex((c) => c.owner_id === userId);
      if (idx !== -1) {
        tx = idx % width;
        ty = Math.floor(idx / width);
      }
    }
    if (tx != null && ty != null) {
      const z = 24;
      setCam({
        x: el.clientWidth / 2 - (tx + 0.5) * z,
        y: el.clientHeight / 2 - (ty + 0.5) * z,
        zoom: z,
      });
    } else {
      const z = Math.max(4, Math.min(el.clientWidth / width, el.clientHeight / height) * 0.85);
      setCam({
        x: (el.clientWidth - width * z) / 2,
        y: (el.clientHeight - height * z) / 2,
        zoom: z,
      });
    }
  };

  const getGridCoords = (clientX: number, clientY: number) => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return null;
    const gx = Math.floor((clientX - rect.left - cam.x) / cam.zoom);
    const gy = Math.floor((clientY - rect.top - cam.y) / cam.zoom);
    if (gx < 0 || gy < 0 || gx >= width || gy >= height) return null;
    return { x: gx, y: gy };
  };

  const handlePointerDown = (e: React.PointerEvent) => {
    const isPainting = (paintMode || e.shiftKey) && activeTool === 'pixel';
    dragRef.current = {
      active: true,
      painting: isPainting,
      sx: e.clientX,
      sy: e.clientY,
      cx: cam.x,
      cy: cam.y,
      moved: false,
      lastPainted: '',
    };
    if (isPainting) {
      const g = getGridCoords(e.clientX, e.clientY);
      if (g) {
        dragRef.current.lastPainted = `${g.x},${g.y}`;
        onCellClick(g.x, g.y, true);
      }
    }
  };

  const handlePointerMove = (e: React.PointerEvent) => {
    const g = getGridCoords(e.clientX, e.clientY);
    setHoverCell(g);

    if (!dragRef.current.active || e.buttons === 0) {
      dragRef.current.active = false;
      dragRef.current.painting = false;
      return;
    }

    if (dragRef.current.painting) {
      if (g) {
        const key = `${g.x},${g.y}`;
        if (key !== dragRef.current.lastPainted) {
          dragRef.current.lastPainted = key;
          onCellClick(g.x, g.y, true);
        }
      }
      return;
    }

    const dx = e.clientX - dragRef.current.sx;
    const dy = e.clientY - dragRef.current.sy;
    if (Math.abs(dx) > 4 || Math.abs(dy) > 4) {
      dragRef.current.moved = true;
    }
    setCam((prev) => ({
      ...prev,
      x: dragRef.current.cx + dx,
      y: dragRef.current.cy + dy,
    }));
  };

  const handlePointerUp = (e: React.PointerEvent) => {
    const wasMoved = dragRef.current.moved;
    const wasPainting = dragRef.current.painting;
    dragRef.current.active = false;
    dragRef.current.painting = false;
    if (wasMoved || wasPainting) return;

    const g = getGridCoords(e.clientX, e.clientY);
    if (!g) return;

    const gp = goldenPixels.find((gpItem) => gpItem.x === g.x && gpItem.y === g.y);
    if (gp && activeTool === 'pixel') {
      setSelectedGolden(gp);
    } else {
      setSelectedGolden(null);
      onCellClick(g.x, g.y);
    }
  };

  const handleMiniMapClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const mini = miniMapRef.current;
    const canvas = canvasRef.current;
    if (!mini || !canvas) return;
    const rect = mini.getBoundingClientRect();
    const gx = ((e.clientX - rect.left) / rect.width) * width;
    const gy = ((e.clientY - rect.top) / rect.height) * height;
    setCam((prev) => ({
      ...prev,
      x: canvas.clientWidth / 2 - gx * prev.zoom,
      y: canvas.clientHeight / 2 - gy * prev.zoom,
    }));
  };

  // Hover cost & building badge (no emojis)
  let hoverLabel: string | null = null;
  if (hoverCell) {
    const cell = cells[hoverCell.y * width + hoverCell.x];
    if (cell) {
      if (cell.building) {
        hoverLabel = `${cell.building.toUpperCase()} Niv.${cell.building_level ?? 1} (${cell.hp} PV)`;
      } else if (cell.is_capital) {
        hoverLabel = 'CAPITALE';
      } else if (activeTool === 'pixel' && userId && cell.owner_id !== userId) {
        if (!cell.owner_id) {
          hoverLabel = '5 EN';
        } else {
          let adj = 0;
          for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) {
            const nx = hoverCell.x + dx;
            const ny = hoverCell.y + dy;
            if (nx >= 0 && ny >= 0 && nx < width && ny < height) {
              if (cells[ny * width + nx]?.owner_id === userId) adj++;
            }
          }
          hoverLabel = adj >= 2 ? '5 EN FLANC' : '10 EN';
        }
      }
    }
  }

  return (
    <div className="relative w-full h-full overflow-hidden bg-slate-950">
      <canvas
        ref={canvasRef}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerLeave={() => setHoverCell(null)}
        className="w-full h-full cursor-crosshair block"
      />

      {hoverCell && hoverLabel && (
        <div className="fixed top-16 left-3 z-30 px-2.5 py-1 clip-chamfer-sm bg-slate-950/95 border border-cyan-500/40 text-xs font-mono font-bold text-cyan-200 pointer-events-none">
          ({hoverCell.x}, {hoverCell.y}) // {hoverLabel}
        </div>
      )}

      <canvas
        ref={miniMapRef}
        width={110}
        height={110}
        onClick={handleMiniMapClick}
        title="Mini-map (cliquez pour vous déplacer)"
        className="hidden sm:block fixed left-3 bottom-24 z-30 clip-chamfer-sm border border-cyan-500/40 bg-slate-950/95 shadow-[0_0_20px_rgba(6,182,212,0.15)] cursor-pointer"
      />

      <div className="fixed right-3 bottom-24 z-30 flex flex-col gap-1.5 font-mono">
        <button
          onClick={() => zoomBy(1.25)}
          title="Zoom +"
          className="w-9 h-9 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-white font-bold shadow-lg"
        >
          +
        </button>
        <button
          onClick={() => zoomBy(0.8)}
          title="Zoom -"
          className="w-9 h-9 clip-chamfer-sm bg-slate-950/95 border border-slate-700 hover:border-cyan-400 text-white font-bold shadow-lg"
        >
          -
        </button>
        <button
          onClick={recenter}
          title="Zoom to capital"
          className="px-2.5 h-9 clip-chamfer-sm bg-emerald-500/20 border border-emerald-400/60 text-emerald-300 text-xs font-bold hover:bg-emerald-500/30 shadow-lg flex items-center gap-1 uppercase"
        >
          <Crosshair className="w-3.5 h-3.5" /> CAPITALE
        </button>
      </div>

      {selectedGolden && (
        <div className="fixed top-20 left-1/2 -translate-x-1/2 z-30 bg-slate-950/95 border border-amber-400/70 clip-chamfer p-3.5 shadow-2xl max-w-xs text-xs font-mono">
          <div className="flex items-center justify-between gap-4 mb-1">
            <span className="font-bold text-amber-300">BALISE OR ({selectedGolden.x}, {selectedGolden.y})</span>
            <button onClick={() => setSelectedGolden(null)} className="text-slate-400 hover:text-white">X</button>
          </div>
          <p className="text-slate-200 mb-2">{selectedGolden.message}</p>
          {selectedGolden.link_url && (
            <a
              href={selectedGolden.link_url}
              target="_blank"
              rel="noopener noreferrer"
              className="text-xs text-sky-400 underline break-all"
            >
              {selectedGolden.link_url}
            </a>
          )}
        </div>
      )}
    </div>
  );
};
