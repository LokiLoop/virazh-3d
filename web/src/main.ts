import init, {
  init as startGame,
  frame as wasmFrame,
  fast_forward as wasmFastForward,
  resize as wasmResize,
  set_input as wasmSetInput,
  start_race as wasmStartRace,
  pause as wasmPause,
  resume as wasmResume,
  to_menu as wasmToMenu,
  hud_json as wasmHudJson,
  events_json as wasmEventsJson,
  info as wasmInfo,
  dbg_json as wasmDbgJson,
  load_car as wasmLoadCar,
  load_props as wasmLoadProps,
  set_lineup as wasmSetLineup,
  select_map as wasmSelectMap,
  maps_json as wasmMapsJson,
  map_shape_json as wasmMapShapeJson,
} from './wasm/virazh.js';
import './style.css';

type Hud = {
  scene: 'menu' | 'race';
  paused?: boolean;
  phase?: 'countdown' | 'racing' | 'finished';
  speed?: number;
  nitro?: number;
  nitroActive?: boolean;
  nitroPerfect?: boolean;
  drift?: boolean;
  airborne?: boolean;
  place?: number;
  total?: number;
  progress?: number;
  time?: number;
  coins?: number;
  countdown?: number;
  finishPlace?: number;
  finishTime?: number;
  wreck?: boolean;
  nearMisses?: number;
  bestAir?: number;
  invuln?: number;
  s?: number;
  d?: number;
  rivals?: [number, number][];
};

type MapShape = { id: number; length: number; half: number; ramps: number[]; pts: number[] };
type GameEvent = { k: string; v: number };

const $ = <T extends HTMLElement>(sel: string) => document.querySelector<T>(sel)!;
const canvas = $<HTMLCanvasElement>('#view');
const el = {
  loading: $('#loading'),
  fatal: $('#fatal'),
  menu: $('#menu'),
  menuBest: $('#menu-best'),
  hud: $('#hud'),
  touch: $('#touch'),
  pause: $('#pause'),
  finish: $('#finish'),
  tint: $('#tint'),
  flash: $('#flash'),
  placeBox: $('#hud-place-box'),
  place: $('#hud-place'),
  progressFill: $('#hud-progress-fill'),
  progressDot: $('#hud-progress-dot'),
  time: $('#hud-time'),
  coins: $('#hud-coins'),
  coinsBox: $('#hud-coins-box'),
  speed: $('#hud-speed'),
  nitroWrap: $('#nitro-wrap'),
  nitroBar: $('#nitro-meter'),
  nitroFill: $('#hud-nitro-fill'),
  nitroHint: $('#nitro-hint'),
  tagDrift: $('#tag-drift'),
  tagAir: $('#tag-air'),
  tagNitro: $('#tag-nitro'),
  countdown: $('#countdown'),
  toast: $('#toast'),
  split: $('#hud-split'),
  wreck: $('#wreck'),
  minimap: $<HTMLCanvasElement>('#minimap'),
  finishPlace: $('#finish-place'),
  finishTime: $('#finish-time'),
  finishCoins: $('#finish-coins'),
  finishMiss: $('#finish-miss'),
  finishRecord: $('#finish-record'),
  steerLeft: $('#steer-left'),
  steerRight: $('#steer-right'),
  btnNitro: $('#btn-nitro'),
  btnDrift: $('#btn-drift'),
  garage: $('#garage'),
  garageBases: $('#garage-bases'),
  garageModels: $('#garage-models'),
  garageName: $('#garage-name'),
  garageClass: $('#garage-class'),
  garagePrice: $('#garage-price'),
  garageStats: $('#garage-stats'),
  garageBlurb: $('#garage-blurb'),
  btnMaps: $('#btn-maps'),
  mapName: $('#map-name'),
  mapMeta: $('#map-meta'),
  maps: $('#maps'),
  mapsGrid: $('#maps-grid'),
  btnMapsClose: $('#btn-maps-close'),
  progressTrack: $('.progress-track'),
};

type Ui = 'loading' | 'menu' | 'race' | 'paused' | 'finish';
let ui: Ui = 'loading';
const isTouch = matchMedia('(pointer: coarse)').matches || 'ontouchstart' in window;
if (isTouch) document.body.classList.add('touch');

// ---------- minimap ----------
let mapShape: MapShape | null = null;
const mmCtx = el.minimap.getContext('2d');

function loadMapShape(id: number) {
  try {
    const shape = JSON.parse(wasmMapShapeJson(id)) as MapShape;
    mapShape = shape && shape.length > 0 && Array.isArray(shape.pts) && shape.pts.length >= 6 ? shape : null;
  } catch (e) {
    console.warn('map shape unavailable:', e);
    mapShape = null;
  }
}

function syncMinimapSize() {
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

function drawMinimap(hud: Hud) {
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
  const u = W / 192;
  const cx = W / 2;
  const cy = H / 2;
  const clipR = Math.min(W, H) / 2 - 1.5 * u;
  const k = (clipR * 2) / 230; // px per metre, 230 m across the minimap
  const sx = (x: number, z: number) => ((x - p.x) * -p.tz + (z - p.z) * p.tx) * k + cx;
  const sy = (x: number, z: number) => -((x - p.x) * p.tx + (z - p.z) * p.tz) * k + cy;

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

  // transverse markers: start/finish and ramps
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
  for (const rs of shape.ramps) {
    bar(rs + 8, 0.4, '#ffd44d', 2.2 * u);
  }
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
  const nx = cx + -p.tx * (clipR - 10 * u);
  const ny = cy + p.tz * (clipR - 10 * u);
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

// ---------- formatting ----------
const fmtTime = (t: number) => {
  const m = Math.floor(t / 60);
  const s = Math.floor(t % 60);
  const cs = Math.floor((t * 100) % 100);
  return `${m}:${String(s).padStart(2, '0')}.${String(cs).padStart(2, '0')}`;
};
const setText = (node: HTMLElement, text: string) => {
  if (node.textContent !== text) node.textContent = text;
};
const toggle = (node: Element, cls: string, on: boolean) => {
  if (node.classList.contains(cls) !== on) node.classList.toggle(cls, on);
};

// ---------- telegram mini app: fullscreen + forced landscape ----------
type TgInsets = { top: number; bottom: number; left: number; right: number };
type TgWebApp = {
  initData?: string;
  version?: string;
  isFullscreen?: boolean;
  isActive?: boolean;
  isOrientationLocked?: boolean;
  safeAreaInset?: TgInsets;
  contentSafeAreaInset?: TgInsets;
  ready(): void;
  expand(): void;
  requestFullscreen?(): void;
  lockOrientation?(): void;
  disableVerticalSwipes?(): void;
  setHeaderColor?(c: string): void;
  setBackgroundColor?(c: string): void;
  setBottomBarColor?(c: string): void;
  isVersionAtLeast?(v: string): boolean;
  onEvent?(e: string, cb: (p?: unknown) => void): void;
  BackButton?: { show(): void; hide(): void; onClick(cb: () => void): void };
};
const tg = (window as unknown as { Telegram?: { WebApp?: TgWebApp } }).Telegram?.WebApp;
const inTelegram = !!tg && !!tg.initData;

// Logical orientation is always landscape: if the viewport itself is portrait, rotate #app 90deg.
function syncView() {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const rotated = vw < vh;
  document.body.classList.toggle('force-land', rotated);
  const lw = rotated ? vh : vw;
  const lh = rotated ? vw : vh;
  const short = lh < 820;
  document.body.classList.toggle('land-short', short);
  document.body.classList.toggle('land-wide', short && lw >= 640);
}

function setupTelegram() {
  if (!inTelegram || !tg) return;
  const bg = '#07040f';
  try {
    tg.ready();
    tg.expand();
    tg.setHeaderColor?.(bg);
    tg.setBackgroundColor?.(bg);
    tg.setBottomBarColor?.(bg);
    tg.disableVerticalSwipes?.();
  } catch (e) {
    console.warn('tg init:', e);
  }

  let fsUnsupported = !(tg.isVersionAtLeast?.('8.0') ?? false) || !tg.requestFullscreen;
  let fsPending = false;
  const tryFullscreen = () => {
    if (fsUnsupported || !tg?.requestFullscreen || tg.isFullscreen || fsPending || document.hidden) return;
    fsPending = true;
    try {
      tg.requestFullscreen();
    } catch {
      fsPending = false;
    }
    window.setTimeout(() => {
      fsPending = false;
    }, 700);
  };
  // Telegram can only lock the current mode; in portrait the CSS rotation keeps the game landscape.
  const lockScreen = () => {
    if (tg.isOrientationLocked) return;
    try {
      tg.lockOrientation?.();
    } catch {
      /* ignore */
    }
  };

  tg.onEvent?.('fullscreenFailed', (p) => {
    fsPending = false;
    if ((p as { error?: string } | undefined)?.error === 'UNSUPPORTED') fsUnsupported = true;
  });
  tg.onEvent?.('fullscreenChanged', () => {
    fsPending = false;
    if (tg.isFullscreen) {
      lockScreen();
      applyResize();
    } else if (!document.hidden && tg.isActive !== false) {
      window.setTimeout(tryFullscreen, 120);
    }
  });
  tg.onEvent?.('safeAreaChanged', () => applyResize());
  tg.onEvent?.('contentSafeAreaChanged', () => applyResize());
  tg.onEvent?.('viewportChanged', (p) => {
    if ((p as { isStateStable?: boolean } | undefined)?.isStateStable) applyResize();
  });
  tg.onEvent?.('activated', () => {
    fsPending = false;
    tryFullscreen();
    lockScreen();
    applyResize();
  });
  tg.onEvent?.('deactivated', () => {
    if (ui === 'race') pauseRace();
    clearInputs();
  });
  tg.onEvent?.('themeChanged', () => {
    try {
      tg.setHeaderColor?.(bg);
      tg.setBackgroundColor?.(bg);
      tg.setBottomBarColor?.(bg);
    } catch {
      /* ignore */
    }
  });
  tg.BackButton?.onClick(() => {
    if (mapsOpen) closeMaps();
    else if (ui === 'race') pauseRace();
    else if (ui === 'paused') resumeRace();
    else if (ui === 'finish') toMenu();
  });

  tryFullscreen();
  lockScreen();
  window.addEventListener(
    'pointerdown',
    () => {
      tryFullscreen();
      lockScreen();
    },
    { capture: true, once: true },
  );
  // Some iOS clients ignore requestFullscreen() without events — poll isFullscreen.
  window.setInterval(() => {
    if (document.hidden || tg.isActive === false || tg.isFullscreen) return;
    tryFullscreen();
  }, 2500);
}

// ---------- layout ----------
function applyResize() {
  syncView();
  const rotated = document.body.classList.contains('force-land');
  const w = rotated ? window.innerHeight : window.innerWidth;
  const h = rotated ? window.innerWidth : window.innerHeight;
  let dpr = Math.min(window.devicePixelRatio || 1, 2);
  const maxPixels = 2_600_000;
  const px = w * dpr * h * dpr;
  if (px > maxPixels) dpr *= Math.sqrt(maxPixels / px);
  const cw = Math.max(1, Math.round(w * dpr));
  const ch = Math.max(1, Math.round(h * dpr));
  if (canvas.width !== cw || canvas.height !== ch) {
    canvas.width = cw;
    canvas.height = ch;
    if (ui !== 'loading') wasmResize(cw, ch);
  }
  syncMinimapSize();
}

// ---------- best record ----------
type Best = { time: number; place: number; splits?: number[] };
type MapInfo = { id: number; name: string; tagline: string; length: number; biome: string; accent: string; ramps: number[] };
const bestKey = (id: number) => (id === 0 ? 'virazh3d.best' : `virazh3d.best.${id}`);
function readBest(mapId: number = currentMapId): Best | null {
  try {
    const raw = localStorage.getItem(bestKey(mapId));
    if (!raw) return null;
    const b = JSON.parse(raw) as Best;
    return typeof b.time === 'number' && b.time > 0 ? b : null;
  } catch {
    return null;
  }
}
function renderBest() {
  const b = readBest();
  if (!b) {
    el.menuBest.classList.add('hidden');
    return;
  }
  el.menuBest.classList.remove('hidden');
  el.menuBest.innerHTML = `<span>РЕКОРД <b>${fmtTime(b.time)}</b></span><span>МЕСТО <b>${b.place}</b></span><span>МОНЕТЫ <b>${readCoins()}</b></span>`;
}
function readCoins(): number {
  try {
    return Number(localStorage.getItem('virazh3d.coins') || 0) | 0;
  } catch {
    return 0;
  }
}
function addCoins(n: number) {
  try {
    localStorage.setItem('virazh3d.coins', String(readCoins() + n));
  } catch {
    /* ignore */
  }
}

// ---------- tracks ----------
let maps: MapInfo[] = [];
let currentMapId = 0;
let mapsOpen = false;
let mapsReturnFocus: HTMLElement | null = null;

const plural = (n: number, forms: [string, string, string]) => {
  const m10 = n % 10;
  const m100 = n % 100;
  if (m10 === 1 && m100 !== 11) return forms[0];
  if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return forms[1];
  return forms[2];
};
const mapTitle = (m: MapInfo) => `${m.length} М · ${m.ramps.length} ${plural(m.ramps.length, ['ТРАМПЛИН', 'ТРАМПЛИНА', 'ТРАМПЛИНОВ'])}`;
const mapInfo = (id: number) => maps.find((m) => m.id === id) ?? null;

function renderRampMarks(m: MapInfo) {
  const track = el.progressTrack;
  track.querySelectorAll('.ramp-mark').forEach((n) => n.remove());
  for (const r of m.ramps) {
    const mark = document.createElement('i');
    mark.className = 'ramp-mark';
    mark.style.left = `${Math.max(0, Math.min(100, (r / m.length) * 100)).toFixed(2)}%`;
    track.append(mark);
  }
}

function renderMapButton() {
  const m = mapInfo(currentMapId) ?? maps[0];
  if (!m) return;
  setText(el.mapName, m.name);
  setText(el.mapMeta, mapTitle(m));
  el.btnMaps.style.setProperty('--map-accent', m.accent);
  document.documentElement.style.setProperty('--map-accent', m.accent);
}

function renderMaps() {
  el.mapsGrid.textContent = '';
  for (const m of maps) {
    const card = document.createElement('button');
    card.type = 'button';
    card.className = 'map-card';
    card.dataset.mapId = String(m.id);
    card.setAttribute('role', 'option');
    const on = m.id === currentMapId;
    card.setAttribute('aria-selected', String(on));
    card.classList.toggle('on', on);
    card.style.setProperty('--map', m.accent);
    const best = readBest(m.id);
    const idx = document.createElement('span');
    idx.className = 'map-idx';
    idx.textContent = String(m.id + 1).padStart(2, '0');
    const name = document.createElement('b');
    name.className = 'map-name';
    name.textContent = m.name;
    const tag = document.createElement('small');
    tag.className = 'map-tagline';
    tag.textContent = m.tagline;
    const foot = document.createElement('span');
    foot.className = 'map-foot';
    const meta = document.createElement('span');
    meta.textContent = mapTitle(m);
    const rec = document.createElement('em');
    rec.textContent = best ? `РЕКОРД ${fmtTime(best.time)}` : `${m.biome.toUpperCase()}`;
    foot.append(meta, rec);
    card.append(idx, name, tag, foot);
    card.addEventListener('click', () => selectMap(m.id));
    el.mapsGrid.append(card);
  }
}

function syncBackButton() {
  if (!inTelegram || !tg?.BackButton) return;
  if (mapsOpen || ui === 'race' || ui === 'paused' || ui === 'finish') tg.BackButton.show();
  else tg.BackButton.hide();
}

function applyMap(id: number, announce = false) {
  const m = mapInfo(id) ?? maps[0];
  if (!m) return;
  currentMapId = m.id;
  try {
    localStorage.setItem('virazh3d.map', String(m.id));
  } catch {
    /* ignore */
  }
  wasmSelectMap(m.id);
  loadMapShape(m.id);
  renderMapButton();
  renderRampMarks(m);
  renderBest();
  if (announce) renderMaps();
}

function selectMap(id: number) {
  if (id === currentMapId) {
    closeMaps();
    return;
  }
  applyMap(id);
  closeMaps();
}

function openMaps() {
  if (ui !== 'menu' || !maps.length) return;
  mapsReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : el.btnMaps;
  renderMaps();
  mapsOpen = true;
  show(el.maps);
  el.btnMaps.setAttribute('aria-expanded', 'true');
  syncBackButton();
  const target = el.mapsGrid.querySelector<HTMLElement>('.map-card.on') ?? el.mapsGrid.querySelector<HTMLElement>('.map-card');
  target?.focus();
}

function closeMaps(restoreFocus = true) {
  if (!mapsOpen) return;
  mapsOpen = false;
  hide(el.maps);
  el.btnMaps.setAttribute('aria-expanded', 'false');
  syncBackButton();
  if (restoreFocus) (mapsReturnFocus ?? el.btnMaps).focus();
  mapsReturnFocus = null;
}

el.btnMaps.addEventListener('click', openMaps);
el.btnMapsClose.addEventListener('click', () => closeMaps());
el.maps.addEventListener('pointerdown', (e) => {
  if (e.target === el.maps) closeMaps();
});
el.mapsGrid.addEventListener('keydown', (e) => {
  const cards = [...el.mapsGrid.querySelectorAll<HTMLElement>('.map-card')];
  const idx = cards.indexOf(document.activeElement as HTMLElement);
  if (idx < 0) return;
  const cols = getComputedStyle(el.mapsGrid).gridTemplateColumns.split(' ').filter(Boolean).length || 2;
  let next = -1;
  if (e.key === 'ArrowRight') next = idx + 1;
  else if (e.key === 'ArrowLeft') next = idx - 1;
  else if (e.key === 'ArrowDown') next = idx + cols;
  else if (e.key === 'ArrowUp') next = idx - cols;
  else if (e.key === 'Home') next = 0;
  else if (e.key === 'End') next = cards.length - 1;
  if (next >= 0 && next < cards.length) {
    e.preventDefault();
    cards[next].focus();
  }
});
el.maps.addEventListener('keydown', (e) => {
  if (e.key !== 'Tab') return;
  const focusables = [
    ...el.maps.querySelectorAll<HTMLElement>('button:not([disabled])'),
  ];
  if (!focusables.length) return;
  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  if (e.shiftKey && document.activeElement === first) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && document.activeElement === last) {
    e.preventDefault();
    first.focus();
  }
});

// ---------- garage ----------
type CarStats = { speed: number; accel: number; handling: number; nitro: number };
type CarInfo = {
  id: string;
  key: number;
  name: string;
  class: string;
  price: number;
  stats: CarStats;
  blurb: string;
  model: string;
  tex: string;
  detail?: string | null;
};
type BaseInfo = { id: string; name: string; tagline: string; accent: string; cars: CarInfo[] };
type CarManifest = { bases: BaseInfo[] };

let manifest: CarManifest | null = null;
const carByKey = new Map<number, CarInfo>();
const baseByKey = new Map<number, BaseInfo>();
const carLoaded = new Set<number>();
const carLoading = new Set<number>();
const carJobs = new Map<number, Promise<void>>();
const prefetchingBases = new Set<string>();
const chipByBase = new Map<string, HTMLButtonElement>();
const modelBtnByKey = new Map<number, HTMLButtonElement>();
let selectedKey = 0;
let activeBaseId = '';
let modelsBaseId = '';

const STAT_LABELS: [keyof CarStats, string][] = [
  ['speed', 'СКОРОСТЬ'],
  ['accel', 'РАЗГОН'],
  ['handling', 'УПРАВЛ.'],
  ['nitro', 'НИТРО'],
];

const fmtPrice = (p: number) => (p <= 0 ? 'СТАРТ' : `${p.toLocaleString('ru-RU')} МОНЕТ`);

async function loadCarAsset(car: CarInfo): Promise<void> {
  if (carLoaded.has(car.key)) return;
  let job = carJobs.get(car.key);
  if (!job) {
    carLoading.add(car.key);
    updateGarage();
    job = (async () => {
      const root = new URL('./assets/cars/', document.baseURI).href;
      const ver = '?v=3';
      const detailUrl = car.detail ? root + car.detail + ver : null;
      const [mv, tx, dt] = await Promise.all([
        fetch(root + car.model + ver),
        fetch(root + car.tex + ver),
        detailUrl ? fetch(detailUrl) : Promise.resolve(null),
      ]);
      if (!mv.ok) throw new Error(`model ${car.model}: HTTP ${mv.status}`);
      if (!tx.ok) throw new Error(`texture ${car.tex}: HTTP ${tx.status}`);
      if (dt && !dt.ok) throw new Error(`detail ${car.detail}: HTTP ${dt.status}`);
      const [vcar, blob, dblob] = await Promise.all([
        mv.arrayBuffer(),
        tx.blob(),
        dt ? dt.blob() : Promise.resolve(null),
      ]);
      const decode = async (b: Blob, raw: boolean): Promise<ImageData> => {
        const bmp = raw
          ? await createImageBitmap(b, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' })
          : await createImageBitmap(b);
        const cv = document.createElement('canvas');
        cv.width = bmp.width;
        cv.height = bmp.height;
        const ctx = cv.getContext('2d', { willReadFrequently: true });
        if (!ctx) throw new Error('canvas 2d unavailable');
        ctx.drawImage(bmp, 0, 0);
        const data = ctx.getImageData(0, 0, bmp.width, bmp.height);
        bmp.close();
        return data;
      };
      const base = await decode(blob, false);
      const rgba = new Uint8Array(base.data);
      let detail: Uint8Array<ArrayBuffer> = new Uint8Array(0);
      let dw = 0;
      let dh = 0;
      if (dblob) {
        const det = await decode(dblob, true);
        detail = new Uint8Array(det.data);
        dw = det.width;
        dh = det.height;
      }
      wasmLoadCar(car.key, new Uint8Array(vcar), rgba, base.width, base.height, detail, dw, dh);
      carLoaded.add(car.key);
    })();
    carJobs.set(car.key, job);
    job.then(
      () => {
        carLoading.delete(car.key);
        carJobs.delete(car.key);
        updateGarage();
        applyLineup();
      },
      (e) => {
        carLoading.delete(car.key);
        carJobs.delete(car.key);
        console.warn('car load failed:', car.id, e);
        updateGarage();
      },
    );
  }
  await job;
}

function applyLineup() {
  if (!manifest || !carLoaded.has(selectedKey)) return;
  const others: number[] = [];
  const kb = manifest.bases.find((b) => b.id === 'kestrel');
  if (kb && !kb.cars.some((c) => c.key === selectedKey)) others.push(kb.cars[0].key);
  for (const b of manifest.bases) {
    if (b.id === 'kestrel') continue;
    if (b.cars.some((c) => c.key === selectedKey)) continue;
    others.push(b.cars[0].key);
  }
  if (others.length < 3) return;
  wasmSetLineup(selectedKey, others[0], others[1], others[2]);
}

function renderModels() {
  const base = manifest?.bases.find((b) => b.id === activeBaseId);
  if (!base) return;
  modelsBaseId = base.id;
  el.garageModels.textContent = '';
  modelBtnByKey.clear();
  for (const car of base.cars) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'model-btn';
    btn.dataset.key = String(car.key);
    btn.setAttribute('aria-pressed', 'false');
    const nm = document.createElement('span');
    nm.className = 'model-name';
    nm.textContent = car.name;
    const badge = document.createElement('span');
    badge.className = 'model-badge';
    badge.textContent = car.class;
    btn.append(nm, badge);
    btn.addEventListener('click', () => selectCar(car.key));
    el.garageModels.append(btn);
    modelBtnByKey.set(car.key, btn);
  }
}

function updateGarage() {
  if (!manifest) {
    hide(el.garage);
    return;
  }
  show(el.garage);
  const base = manifest.bases.find((b) => b.id === activeBaseId) ?? manifest.bases[0];
  for (const b of manifest.bases) {
    const chip = chipByBase.get(b.id);
    if (!chip) continue;
    const on = b.id === base.id;
    chip.classList.toggle('on', on);
    chip.setAttribute('aria-selected', String(on));
  }
  el.garage.style.setProperty('--accent', base.accent);
  if (modelsBaseId !== base.id) renderModels();
  for (const [key, btn] of modelBtnByKey) {
    const on = key === selectedKey;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-pressed', String(on));
    const busy = carLoading.has(key) && !carLoaded.has(key);
    btn.classList.toggle('loading', busy);
    const badge = btn.querySelector<HTMLElement>('.model-badge');
    if (badge) badge.textContent = busy ? '…' : (carByKey.get(key)?.class ?? '');
  }
  const sel = carByKey.get(selectedKey);
  if (!sel) return;
  setText(el.garageName, sel.name);
  setText(el.garageClass, sel.class);
  setText(el.garagePrice, fmtPrice(sel.price));
  el.garagePrice.classList.toggle('free', sel.price <= 0);
  setText(el.garageBlurb, sel.blurb);
  if (el.garageStats.dataset.for !== String(sel.key)) {
    el.garageStats.dataset.for = String(sel.key);
    el.garageStats.innerHTML = STAT_LABELS.map(([k, label]) => {
      const v = Math.max(0, Math.min(5, sel.stats[k]));
      const segs = Array.from({ length: 5 }, (_, i) => `<i${i < v ? ' class="on"' : ''}></i>`).join('');
      return `<span class="stat" role="img" aria-label="${label} ${v} из 5"><small>${label}</small><span class="seg">${segs}</span></span>`;
    }).join('');
  }
}

function prefetchBase(baseId: string) {
  if (!manifest || prefetchingBases.has(baseId)) return;
  const base = manifest.bases.find((b) => b.id === baseId);
  if (!base) return;
  prefetchingBases.add(baseId);
  void (async () => {
    for (const c of base.cars) {
      if (activeBaseId !== baseId) {
        prefetchingBases.delete(baseId);
        return;
      }
      if (!carLoaded.has(c.key)) await loadCarAsset(c).catch(() => {});
    }
  })();
}

function selectCar(key: number) {
  const car = carByKey.get(key);
  if (!car) return;
  selectedKey = key;
  const b = baseByKey.get(key);
  if (b) activeBaseId = b.id;
  try {
    localStorage.setItem('virazh3d.car', String(key));
  } catch {
    /* ignore */
  }
  updateGarage();
  if (carLoaded.has(key)) {
    applyLineup();
  } else {
    loadCarAsset(car)
      .then(() => {
        if (selectedKey === key) applyLineup();
      })
      .catch(() => {});
  }
  if (b) prefetchBase(b.id);
}

function buildGarage() {
  if (!manifest) return;
  el.garageBases.textContent = '';
  chipByBase.clear();
  for (const b of manifest.bases) {
    const chip = document.createElement('button');
    chip.type = 'button';
    chip.className = 'base-chip';
    chip.setAttribute('role', 'tab');
    chip.setAttribute('aria-selected', 'false');
    chip.style.setProperty('--chip', b.accent);
    chip.title = b.tagline;
    const dot = document.createElement('i');
    dot.setAttribute('aria-hidden', 'true');
    const nm = document.createElement('span');
    nm.textContent = b.name;
    chip.append(dot, nm);
    chip.addEventListener('click', () => {
      const hero = b.cars[0];
      if (hero && (b.id !== activeBaseId || selectedKey !== hero.key)) selectCar(hero.key);
    });
    el.garageBases.append(chip);
    chipByBase.set(b.id, chip);
  }
}

async function loadCars(): Promise<number> {
  const t0 = performance.now();
  const res = await fetch(new URL('./assets/cars/manifest.json?v=3', document.baseURI));
  if (!res.ok) throw new Error(`manifest HTTP ${res.status}`);
  manifest = (await res.json()) as CarManifest;
  for (const b of manifest.bases) {
    for (const c of b.cars) {
      carByKey.set(c.key, c);
      baseByKey.set(c.key, b);
    }
  }
  let saved = NaN;
  try {
    saved = Number(localStorage.getItem('virazh3d.car'));
  } catch {
    /* ignore */
  }
  selectedKey = carByKey.has(saved) ? saved : manifest.bases[0].cars[0].key;
  activeBaseId = baseByKey.get(selectedKey)?.id ?? manifest.bases[0].id;
  buildGarage();
  updateGarage();
  const need = new Map<number, CarInfo>();
  for (const b of manifest.bases) need.set(b.cars[0].key, b.cars[0]);
  const sel = carByKey.get(selectedKey);
  if (sel) need.set(sel.key, sel);
  await Promise.all(
    [...need.values()].map((c) => loadCarAsset(c).catch((e) => console.warn('car failed:', c.id, e))),
  );
  applyLineup();
  prefetchBase(activeBaseId);
  return performance.now() - t0;
}

// ---------- input ----------
const keys = { left: false, right: false, nitro: false, drift: false };
let steerTouch = 0;
let touchNitro = false;
let touchDrift = false;
const zonePointers = { left: new Set<number>(), right: new Set<number>() };
const nitroPointers = new Set<number>();
const driftPointers = new Set<number>();
let lastSent = '';

function computeInput() {
  let steer = (keys.right ? 1 : 0) - (keys.left ? 1 : 0);
  steer += steerTouch;
  steer = Math.max(-1, Math.min(1, steer));
  const nitro = keys.nitro || touchNitro;
  const drift = keys.drift || touchDrift;
  const sig = `${steer}|${nitro}|${drift}`;
  if (sig !== lastSent) {
    lastSent = sig;
    wasmSetInput(steer, nitro, drift);
  }
  return { nitro, drift, steer };
}

function clearInputs() {
  keys.left = keys.right = keys.nitro = keys.drift = false;
  zonePointers.left.clear();
  zonePointers.right.clear();
  nitroPointers.clear();
  driftPointers.clear();
  steerTouch = 0;
  touchNitro = touchDrift = false;
  el.steerLeft.classList.remove('down');
  el.steerRight.classList.remove('down');
  el.btnNitro.classList.remove('down');
  el.btnDrift.classList.remove('down');
  lastSent = '';
  wasmSetInput(0, false, false);
}

const refreshSteerTouch = () => {
  steerTouch = (zonePointers.right.size > 0 ? 1 : 0) - (zonePointers.left.size > 0 ? 1 : 0);
  steerView();
};
const steerView = () => {
  el.steerLeft.classList.toggle('down', zonePointers.left.size > 0);
  el.steerRight.classList.toggle('down', zonePointers.right.size > 0);
};

function bindZone(node: HTMLElement, set: Set<number>) {
  node.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    node.setPointerCapture(e.pointerId);
    set.add(e.pointerId);
    refreshSteerTouch();
  });
  const up = (e: PointerEvent) => {
    set.delete(e.pointerId);
    refreshSteerTouch();
  };
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  node.addEventListener('lostpointercapture', up);
}
bindZone(el.steerLeft, zonePointers.left);
bindZone(el.steerRight, zonePointers.right);

function bindHold(node: HTMLElement, set: Set<number>, onChange: () => void) {
  node.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    node.setPointerCapture(e.pointerId);
    set.add(e.pointerId);
    onChange();
  });
  const up = (e: PointerEvent) => {
    set.delete(e.pointerId);
    onChange();
  };
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  node.addEventListener('lostpointercapture', up);
}
bindHold(el.btnNitro, nitroPointers, () => {
  touchNitro = nitroPointers.size > 0;
  el.btnNitro.classList.toggle('down', touchNitro);
});
bindHold(el.btnDrift, driftPointers, () => {
  touchDrift = driftPointers.size > 0;
  el.btnDrift.classList.toggle('down', touchDrift);
});

window.addEventListener('keydown', (e) => {
  if (e.code === 'Escape') {
    if (mapsOpen) closeMaps();
    else if (ui === 'race') pauseRace();
    else if (ui === 'paused') resumeRace();
    return;
  }
  if (ui !== 'race') return;
  switch (e.code) {
    case 'ArrowLeft':
    case 'KeyA':
      keys.left = true;
      e.preventDefault();
      break;
    case 'ArrowRight':
    case 'KeyD':
      keys.right = true;
      e.preventDefault();
      break;
    case 'Space':
    case 'ShiftLeft':
    case 'ShiftRight':
    case 'ControlLeft':
    case 'ControlRight':
    case 'ArrowUp':
    case 'ArrowDown':
      e.preventDefault();
      break;
  }
  if (e.code === 'Space') keys.nitro = true;
  if (e.code === 'ShiftLeft' || e.code === 'ShiftRight') keys.drift = true;
});
window.addEventListener('keyup', (e) => {
  switch (e.code) {
    case 'ArrowLeft':
    case 'KeyA':
      keys.left = false;
      break;
    case 'ArrowRight':
    case 'KeyD':
      keys.right = false;
      break;
    case 'Space':
      keys.nitro = false;
      break;
    case 'ShiftLeft':
    case 'ShiftRight':
      keys.drift = false;
      break;
  }
});
window.addEventListener('blur', () => {
  clearInputs();
});
document.addEventListener('contextmenu', (e) => e.preventDefault());

// ---------- screens ----------
function show(node: HTMLElement) {
  node.classList.remove('hidden');
}
function hide(node: HTMLElement) {
  node.classList.add('hidden');
}

function setUi(next: Ui) {
  if (next !== 'menu' && mapsOpen) closeMaps(false);
  ui = next;
  hide(el.menu);
  hide(el.pause);
  hide(el.finish);
  hide(el.hud);
  hide(el.touch);
  el.tint.style.opacity = '0';
  if (next === 'menu') {
    renderBest();
    show(el.menu);
  } else if (next === 'race' || next === 'paused' || next === 'finish') {
    show(el.hud);
    syncMinimapSize();
    if (next === 'race' && isTouch) show(el.touch);
    if (next === 'paused') show(el.pause);
    if (next === 'finish') show(el.finish);
  }
  syncBackButton();
}

let countdownHideT = 0;
let toastT = 0;
let finishT = 0;
let goFlashT = 0;

function showCountdown(text: string, go = false) {
  const c = el.countdown;
  c.textContent = text;
  c.classList.remove('hidden');
  c.classList.toggle('go', go);
  c.classList.remove('pop');
  void c.offsetWidth;
  c.classList.add('pop');
  clearTimeout(countdownHideT);
  countdownHideT = window.setTimeout(() => hide(c), go ? 750 : 920);
}

function showToast(text: string, cls = '', ms = 1100) {
  const t = el.toast;
  t.textContent = text;
  t.className = 'toast on ' + cls;
  clearTimeout(toastT);
  toastT = window.setTimeout(() => {
    t.classList.remove('on');
  }, ms);
}

function flash(cls: 'go' | 'crash' | 'gold') {
  el.flash.className = '';
  void el.flash.offsetWidth;
  el.flash.className = cls;
  clearTimeout(goFlashT);
  goFlashT = window.setTimeout(() => {
    el.flash.className = '';
  }, 620);
}

let splitTimes: number[] = [];
let splitT = 0;

function startRace() {
  clearTimeout(finishT);
  clearTimeout(splitT);
  splitTimes = [];
  el.split.classList.add('hidden');
  el.split.classList.remove('show');
  el.split.textContent = '';
  clearInputs();
  hide(el.countdown);
  hide(el.wreck);
  el.toast.classList.remove('on');
  el.flash.className = '';
  el.finishRecord.classList.add('hidden');
  setUi('race');
  wasmStartRace();
}

function toMenu() {
  clearTimeout(finishT);
  clearInputs();
  wasmToMenu();
  setUi('menu');
}

function pauseRace() {
  if (ui !== 'race') return;
  wasmPause();
  clearInputs();
  setUi('paused');
}

function resumeRace() {
  if (ui !== 'paused') return;
  wasmResume();
  setUi('race');
}

$('#btn-start').addEventListener('click', startRace);
$('#btn-pause').addEventListener('click', pauseRace);
$('#btn-resume').addEventListener('click', resumeRace);
$('#btn-restart').addEventListener('click', startRace);
$('#btn-to-menu').addEventListener('click', toMenu);
$('#btn-again').addEventListener('click', startRace);
$('#btn-finish-menu').addEventListener('click', toMenu);

document.addEventListener('visibilitychange', () => {
  if (document.hidden && ui === 'race') pauseRace();
});

// ---------- HUD ----------
let lastCoins = 0;
function updateHud(hud: Hud) {
  if (hud.scene !== 'race' || ui === 'menu') return;
  setText(el.speed, String(Math.round(hud.speed ?? 0)));
  const nitro = hud.nitro ?? 0;
  const active = !!hud.nitroActive;
  const perfect = !!hud.nitroPerfect;
  el.nitroFill.style.width = `${(nitro * 100).toFixed(1)}%`;
  toggle(el.nitroBar, 'ready', nitro >= 0.7 && !active);
  toggle(el.nitroBar, 'active', active);
  toggle(el.nitroBar, 'perfect', active && perfect);
  toggle(el.nitroWrap, 'active', active);
  setText(el.nitroHint, active ? (perfect ? 'ИДЕАЛЬНО' : 'АКТИВНО') : nitro >= 0.7 ? 'ГОТОВ К СТАРТУ' : 'НАКОПИ 70%+');
  el.nitroBar.setAttribute('aria-valuenow', String(Math.round(nitro * 100)));

  const place = hud.place ?? 1;
  setText(el.place, String(place));
  toggle(el.placeBox, 'first', place === 1);
  const prog = Math.max(0, Math.min(1, hud.progress ?? 0));
  el.progressFill.style.width = `${(prog * 100).toFixed(2)}%`;
  el.progressDot.style.left = `${(prog * 100).toFixed(2)}%`;
  setText(el.time, fmtTime(hud.time ?? 0));
  const coins = hud.coins ?? 0;
  setText(el.coins, String(coins));
  if (coins > lastCoins) {
    el.coinsBox.classList.remove('bump');
    void el.coinsBox.offsetWidth;
    el.coinsBox.classList.add('bump');
  }
  lastCoins = coins;

  toggle(el.tagDrift, 'on', !!hud.drift);
  toggle(el.tagAir, 'on', !!hud.airborne);
  toggle(el.tagNitro, 'on', active);
  toggle(el.tagNitro, 'perfect', active && perfect);
  setText(el.tagNitro, active ? (perfect ? 'ИДЕАЛЬНЫЙ НИТРО' : 'НИТРО') : 'НИТРО');
  el.tint.style.opacity = active ? (perfect ? '1' : '0.55') : '0';
  toggle(el.wreck, 'hidden', !hud.wreck);
  drawMinimap(hud);
}

function handleEvent(ev: GameEvent, hud: Hud) {
  switch (ev.k) {
    case 'countdown':
      showCountdown(String(Math.round(ev.v)));
      break;
    case 'go':
      showCountdown('GO!', true);
      flash('go');
      break;
    case 'coin':
      break;
    case 'near_miss':
      showToast('ПРОЛЁТ +НИТРО', 'pink', 900);
      break;
    case 'sector':
      showSplit(ev.v);
      break;
    case 'nitro_start':
      showToast('НИТРО!', 'pink', 900);
      break;
    case 'nitro_perfect':
      showToast('ИДЕАЛЬНЫЙ НИТРО!', 'gold', 1300);
      flash('gold');
      break;
    case 'jump':
      break;
    case 'land':
      if (ev.v >= 0.75) showToast('ЧИСТОЕ ПРИЗЕМЛЕНИЕ +НИТРО', 'gold', 1200);
      break;
    case 'crash':
      flash('crash');
      break;
    case 'finish':
      onFinish(hud);
      break;
  }
}

function showSplit(t: number) {
  const idx = splitTimes.length;
  if (idx >= 2) return;
  splitTimes.push(t);
  const prev = readBest()?.splits?.[idx];
  const delta = typeof prev === 'number' ? t - prev : null;
  const deltaTxt =
    delta === null
      ? ''
      : ` <b class="${delta <= 0 ? 'neg' : 'pos'}">${delta <= 0 ? '−' : '+'}${Math.abs(delta).toFixed(2)}</b>`;
  el.split.innerHTML = `СЕКТОР ${idx + 1} · ${fmtTime(t)}${deltaTxt}`;
  el.split.classList.remove('hidden', 'show');
  void el.split.offsetWidth;
  el.split.classList.add('show');
  clearTimeout(splitT);
  splitT = window.setTimeout(() => {
    el.split.classList.remove('show');
    el.split.classList.add('hidden');
  }, 2300);
}

function onFinish(hud: Hud) {
  const data = {
    place: hud.finishPlace || hud.place || 1,
    time: hud.finishTime || hud.time || 0,
    coins: hud.coins ?? 0,
    miss: hud.nearMisses ?? 0,
  };
  clearTimeout(finishT);
  finishT = window.setTimeout(() => {
    if (ui !== 'race') return;
    showFinish(data);
  }, 1100);
}

function showFinish(data: { place: number; time: number; coins: number; miss: number }) {
  setText(el.finishPlace, String(data.place));
  setText(el.finishTime, fmtTime(data.time));
  setText(el.finishCoins, String(data.coins));
  setText(el.finishMiss, String(data.miss));
  const best = readBest();
  const isRecord = !best || data.time < best.time;
  if (isRecord) {
    try {
      const splits = splitTimes.length ? [...splitTimes, data.time] : [];
      localStorage.setItem(bestKey(currentMapId), JSON.stringify({ time: data.time, place: data.place, splits }));
    } catch {
      /* ignore */
    }
  }
  toggle(el.finishRecord, 'hidden', !isRecord);
  addCoins(data.coins);
  clearInputs();
  setUi('finish');
}

// ---------- main loop ----------
let last = 0;
let frames = 0;
let fps = 0;
let fpsAcc = 0;
let fpsFrames = 0;
let lastHud: Hud = { scene: 'menu' };

function loop(now: number) {
  const dt = last ? now - last : 16.67;
  last = now;
  frames++;
  if (dt > 0 && dt < 500) {
    fpsAcc += dt;
    fpsFrames++;
    if (fpsAcc >= 500) {
      fps = (fpsFrames * 1000) / fpsAcc;
      fpsAcc = 0;
      fpsFrames = 0;
    }
  }
  try {
    if (ui === 'race') {
      computeInput();
      wasmFrame(dt);
      const hud = JSON.parse(wasmHudJson()) as Hud;
      lastHud = hud;
      updateHud(hud);
      const evs = JSON.parse(wasmEventsJson()) as GameEvent[];
      for (const ev of evs) handleEvent(ev, hud);
    } else {
      wasmFrame(dt);
      if (ui === 'paused') {
        // keep HUD frozen; nothing to do
      }
    }
  } catch (e) {
    fatal(e);
    return;
  }
  requestAnimationFrame(loop);
}

function fatal(e: unknown) {
  console.error(e);
  hide(el.loading);
  show(el.fatal);
  el.fatal.textContent = 'Ошибка: ' + (e instanceof Error ? e.message : String(e));
}

async function boot() {
  applyResize();
  const t0 = performance.now();
  const propsP = fetch(new URL('./assets/sculta/props.bin', document.baseURI))
    .then((r) => (r.ok ? r.arrayBuffer() : null))
    .catch(() => null);
  await init({ module_or_path: new URL('./wasm/virazh_bg.wasm', import.meta.url) });
  const t1 = performance.now();
  let propsModels = 0;
  try {
    const pb = await propsP;
    if (pb) propsModels = wasmLoadProps(new Uint8Array(pb));
  } catch (e) {
    console.warn('sculta props unavailable:', e);
  }
  await startGame(canvas);
  const t2 = performance.now();
  const loadText = document.querySelector<HTMLElement>('.loading-text');
  try {
    maps = JSON.parse(wasmMapsJson()) as MapInfo[];
  } catch (e) {
    console.warn('maps unavailable:', e);
  }
  let savedMap = 0;
  try {
    savedMap = Number(localStorage.getItem('virazh3d.map') || 0);
  } catch {
    /* ignore */
  }
  if (maps.length) {
    if (loadText) loadText.textContent = 'Загрузка трасс…';
    applyMap(mapInfo(savedMap) ? savedMap : 0);
  }
  if (loadText) loadText.textContent = 'Загрузка машин…';
  let carsMs = 0;
  try {
    carsMs = await loadCars();
  } catch (e) {
    console.warn('cars unavailable:', e);
  }
  const t3 = performance.now();
  window.addEventListener('resize', applyResize);
  window.addEventListener('orientationchange', () => {
    applyResize();
    window.setTimeout(applyResize, 250);
  });
  window.visualViewport?.addEventListener('resize', applyResize);
  hide(el.loading);
  setUi('menu');
  (window as unknown as Record<string, unknown>).__virazh = {
    ready: true,
    wasmMs: t1 - t0,
    gpuMs: t2 - t1,
    carsMs: t3 - t2,
    propsModels,
    cars: () => manifest,
    selectedCar: () => selectedKey,
    carLoaded: (k: number) => carLoaded.has(k),
    selectCar,
    info: () => wasmInfo(),
    hud: () => JSON.parse(wasmHudJson()),
    events: () => JSON.parse(wasmEventsJson()),
    dbg: () => JSON.parse(wasmDbgJson()),
    start: startRace,
    toMenu,
    pause: pauseRace,
    resume: resumeRace,
    setInput: (steer: number, nitro: boolean, drift: boolean) => wasmSetInput(steer, nitro, drift),
    frame: (dt: number) => wasmFrame(dt),
    fastForward: (s: number) => wasmFastForward(s),
    stats: () => ({ fps, frames, ui, size: [canvas.width, canvas.height] }),
    best: (id?: number) => readBest(id ?? currentMapId),
    splits: () => splitTimes,
    maps: () => maps,
    map: () => currentMapId,
    minimap: () => ({
      height: el.minimap.height,
      width: el.minimap.width,
      points: mapShape ? mapShape.pts.length / 2 : 0,
      s: lastHud.s ?? null,
      d: lastHud.d ?? null,
    }),
    selectMap: (id: number) => {
      if (ui === 'menu') applyMap(id);
    },
    openMaps,
    closeMaps,
    rampMarks: () => [...el.progressTrack.querySelectorAll<HTMLElement>('.ramp-mark')].map((n) => n.style.left),
    layout: () => ({
      forceLand: document.body.classList.contains('force-land'),
      landShort: document.body.classList.contains('land-short'),
      landWide: document.body.classList.contains('land-wide'),
      logical: document.body.classList.contains('force-land')
        ? [window.innerHeight, window.innerWidth]
        : [window.innerWidth, window.innerHeight],
      fullscreen: !!tg?.isFullscreen,
      orientationLocked: !!tg?.isOrientationLocked,
    }),
  };
  requestAnimationFrame((t) => {
    last = t;
    requestAnimationFrame(loop);
  });
}

setupTelegram();
boot().catch(fatal);
