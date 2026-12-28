// Heading-up Forza-style minimap rendered on a 2D canvas.

import { wasmMapShapeJson, wasmTrackShapeJson, type Hud, type MapShape } from './api';
import { el } from './dom';

let mapShape: MapShape | null = null;
const mmCtx = el.minimap.getContext('2d');

function acceptShape(shape: MapShape | null) {
  mapShape = shape && shape.length > 0 && Array.isArray(shape.pts) && shape.pts.length >= 6 ? shape : null;
}

export function loadMapShape(id: number) {
  try {
    acceptShape(JSON.parse(wasmMapShapeJson(id)) as MapShape);
  } catch (e) {
    console.warn('map shape unavailable:', e);
    acceptShape(null);
  }
}

/** Reloads minimap geometry for the currently active track (built-in or seed). */
export function loadCurrentShape() {
  try {
    acceptShape(JSON.parse(wasmTrackShapeJson()) as MapShape);
  } catch (e) {
    console.warn('track shape unavailable:', e);
    acceptShape(null);
  }
}

export function syncMinimapSize() {
  const rect = el.minimap.getBoundingClientRect();
  if (rect.width < 2) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(2, Math.round(rect.width * dpr));
  const h = Math.max(2, Math.round(rect.height * dpr));
  if (el.minimap.width !== w || el.minimap.height !== h) {
    el.minimap.width = w;
    el.minimap.height = h;
  }
}

export function minimapInfo() {
  return {
    height: el.minimap.height,
    width: el.minimap.width,
    points: mapShape ? mapShape.pts.length / 2 : 0,
  };
}

export function drawMinimap(hud: Hud) {
  const ctx = mmCtx;
  const shape = mapShape;
  if (!ctx || !shape || hud.s === undefined || hud.d === undefined) return;
  const W = el.minimap.width;
  const H = el.minimap.height;
  const n = shape.pts.length >> 1;
  const len = shape.length;
  if (W < 8 || H < 8 || n < 3 || len <= 0) return;
  const pts = shape.pts;
  const wrap = (s: number) => ((s % len) + len) % len;
  const centerAt = (s: number): [number, number] => {
    const f = (wrap(s) / len) * n;
    const i0 = Math.floor(f) % n;
    const i1 = (i0 + 1) % n;
    const t = f - Math.floor(f);
    return [pts[i0 * 2] + (pts[i1 * 2] - pts[i0 * 2]) * t, pts[i0 * 2 + 1] + (pts[i1 * 2 + 1] - pts[i0 * 2 + 1]) * t];
  };
  // World position + heading at (s, d); the closed shape polyline supplies the local frame.
  const at = (s: number, d: number) => {
    const p = centerAt(s);
    const a = centerAt(s - 2);
    const b = centerAt(s + 2);
    let tx = b[0] - a[0];
    let tz = b[1] - a[1];
    const l = Math.hypot(tx, tz) || 1;
    tx /= l;
    tz /= l;
    return { x: p[0] - tz * d, z: p[1] + tx * d, tx, tz };
  };
  const p = at(hud.s, hud.d);
  // Heading-up: rotate the map by the car's own heading relative to the track tangent.
  const h = hud.heading ?? 0;
  const ch = Math.cos(h);
  const sh = Math.sin(h);
  const fx = p.tx * ch - p.tz * sh;
  const fz = p.tz * ch + p.tx * sh;
  const rx = -p.tz * ch - p.tx * sh;
  const rz = p.tx * ch - p.tz * sh;
  const u = W / 192;
  const cx = W / 2;
  const cy = H / 2;
  const clipR = Math.min(W, H) / 2 - 1.5 * u;
  const k = (clipR * 2) / 230; // px per metre, 230 m across the minimap
  const sx = (x: number, z: number) => ((x - p.x) * rx + (z - p.z) * rz) * k + cx;
  const sy = (x: number, z: number) => -((x - p.x) * fx + (z - p.z) * fz) * k + cy;

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, W, H);
  const bg = ctx.createRadialGradient(cx, cy, clipR * 0.1, cx, cy, clipR);
  bg.addColorStop(0, 'rgba(25,15,48,0.9)');
  bg.addColorStop(1, 'rgba(7,4,16,0.95)');
  ctx.beginPath();
  ctx.arc(cx, cy, clipR, 0, Math.PI * 2);
  ctx.fillStyle = bg;
  ctx.fill();
  ctx.save();
  ctx.beginPath();
  ctx.arc(cx, cy, clipR, 0, Math.PI * 2);
  ctx.clip();

  // road ribbon
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  ctx.beginPath();
  for (let i = 0; i <= n; i++) {
    const q = i % n;
    const X = sx(pts[q * 2], pts[q * 2 + 1]);
    const Y = sy(pts[q * 2], pts[q * 2 + 1]);
    if (i === 0) ctx.moveTo(X, Y);
    else ctx.lineTo(X, Y);
  }
  ctx.closePath();
  const roadW = shape.half * 2 * k;
  ctx.strokeStyle = 'rgba(4,2,10,0.88)';
  ctx.lineWidth = roadW + 4.2 * u;
  ctx.stroke();
  ctx.strokeStyle = 'rgba(208,199,232,0.9)';
  ctx.lineWidth = roadW;
  ctx.stroke();

  // transverse markers: start/finish
  const bar = (s: number, pad: number, color: string, width: number, dash: number[] = []) => {
    const c = at(s, 0);
    const rx = -c.tz;
    const rz = c.tx;
    const hw = shape.half + pad;
    ctx.setLineDash(dash);
    ctx.beginPath();
    ctx.moveTo(sx(c.x - rx * hw, c.z - rz * hw), sy(c.x - rx * hw, c.z - rz * hw));
    ctx.lineTo(sx(c.x + rx * hw, c.z + rz * hw), sy(c.x + rx * hw, c.z + rz * hw));
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.stroke();
    ctx.setLineDash([]);
  };
  ctx.lineCap = 'butt';
  bar(0, 0.8, '#ffffff', 3.2 * u);
  bar(0, 0.8, '#120a24', 3.2 * u, [2.6 * u, 2.6 * u]);

  // rivals
  const rivalCols = ['#31d7ff', '#ff4bb0', '#a6ef45'];
  (hud.rivals ?? []).forEach((rv, i) => {
    const q = at(rv[0], rv[1]);
    let X = sx(q.x, q.z) - cx;
    let Y = sy(q.x, q.z) - cy;
    const dist = Math.hypot(X, Y);
    const maxR = clipR - 5 * u;
    let r = 3.1 * u;
    let alpha = 1;
    if (dist > maxR) {
      // out of range: pin the dot to the rim so you still see where rivals are
      X *= maxR / dist;
      Y *= maxR / dist;
      r = 2.5 * u;
      alpha = 0.85;
    }
    ctx.globalAlpha = alpha;
    ctx.beginPath();
    ctx.arc(cx + X, cy + Y, r, 0, Math.PI * 2);
    ctx.fillStyle = rivalCols[i % rivalCols.length];
    ctx.fill();
    ctx.lineWidth = 1.2 * u;
    ctx.strokeStyle = 'rgba(8,4,20,0.9)';
    ctx.stroke();
    ctx.globalAlpha = 1;
  });
  ctx.restore();

  // player arrow (always centered, heading-up)
  const a = 11.5 * u;
  ctx.save();
  ctx.translate(cx, cy);
  ctx.beginPath();
  ctx.moveTo(0, -a);
  ctx.lineTo(a * 0.64, a * 0.72);
  ctx.lineTo(0, a * 0.34);
  ctx.lineTo(-a * 0.64, a * 0.72);
  ctx.closePath();
  const arrowG = ctx.createLinearGradient(0, -a, 0, a);
  arrowG.addColorStop(0, '#fff6d8');
  arrowG.addColorStop(0.5, '#ffc24d');
  arrowG.addColorStop(1, '#ff6a1a');
  ctx.fillStyle = arrowG;
  ctx.fill();
  ctx.lineJoin = 'round';
  ctx.lineWidth = 1.5 * u;
  ctx.strokeStyle = 'rgba(8,4,20,0.9)';
  ctx.stroke();
  ctx.restore();

  // north marker rides the rim as the map rotates
  const nx = cx - rz * (clipR - 10 * u);
  const ny = cy + fz * (clipR - 10 * u);
  ctx.beginPath();
  ctx.arc(nx, ny, 8.5 * u, 0, Math.PI * 2);
  ctx.fillStyle = 'rgba(9,5,22,0.94)';
  ctx.fill();
  ctx.lineWidth = 1.2 * u;
  ctx.strokeStyle = 'rgba(255,212,77,0.75)';
  ctx.stroke();
  ctx.fillStyle = '#fff3d0';
  ctx.font = `900 ${11 * u}px system-ui, -apple-system, sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('N', nx, ny + 0.6 * u);

  ctx.beginPath();
  ctx.arc(cx, cy, clipR, 0, Math.PI * 2);
  ctx.strokeStyle = 'rgba(255,255,255,0.12)';
  ctx.lineWidth = 1.5 * u;
  ctx.stroke();
}
