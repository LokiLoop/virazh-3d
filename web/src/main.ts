// Boot, main loop, Telegram wiring and the test/debug surface `window.__virazh`.

import {
  init,
  startGame,
  wasmDbgJson,
  wasmEventsJson,
  wasmFastForward,
  wasmFrame,
  wasmHudJson,
  wasmInfo,
  wasmLoadProps,
  wasmMapsJson,
  wasmResize,
  wasmSetInput,
  wasmPluginsJson,
  wasmSettingsJson,
  type GameEvent,
  type Hud,
  type MapInfo,
} from './api';
import {
  audioBoot,
  audioDebug,
  flushAudio,
  playerNext,
  playerPrev,
  playerSeek,
  playerState,
  playerToggle,
  setMuted,
  uiCue,
} from './audio';
import { canvas, el, hide, show } from './dom';
import { clearInputs, computeInput, initInput, tiltState } from './input';
import {
  applyMap,
  applyStoredPaints,
  applyStoredRims,
  buyOrSelect,
  closeGarage,
  closeMaps,
  garageState,
  getCurrentMapId,
  getManifest,
  getMaps,
  initMaps,
  isCarLoaded,
  loadCars,
  mapInfo,
  openGarage,
  openMaps,
  selectCar,
  selectedCarKey,
  syncBackButton,
  syncMenuUi,
  tourStats,
  tryUpgrade,
} from './menu';
import { minimapInfo, syncMinimapSize } from './minimap';
import { state } from './state';
import { addCoins, readBest, readCoins, readSavedMap } from './storage';
import { readPaints } from './paint';
import { readRims } from './rims';
import { readBook, tunedCar, type UpgradeKey } from './upgrades';
import { inTelegram, setupTelegram, syncView, tg } from './telegram';
import {
  getLastHud,
  getSplitTimes,
  handleEscape,
  handleEvent,
  pauseRace,
  resumeRace,
  setUi,
  startRace,
  toMenu,
  updateHud,
} from './ui';
import './style.css';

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
    if (state.ui !== 'loading') wasmResize(cw, ch);
  }
  syncMinimapSize();
}

// ---------- main loop ----------
let last = 0;
let frames = 0;
let fps = 0;
let fpsAcc = 0;
let fpsFrames = 0;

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
    if (state.ui === 'race') {
      computeInput();
      wasmFrame(dt);
      const hud = JSON.parse(wasmHudJson()) as Hud;
      updateHud(hud);
      const evs = JSON.parse(wasmEventsJson()) as GameEvent[];
      for (const ev of evs) handleEvent(ev, hud);
    } else {
      wasmFrame(dt);
    }
    flushAudio();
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

function onBack() {
  if (state.mapsOpen) closeMaps();
  else if (state.garageOpen) closeGarage();
  else if (state.ui === 'race') pauseRace();
  else if (state.ui === 'paused') resumeRace();
  else if (state.ui === 'finish') toMenu();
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
    initMaps(JSON.parse(wasmMapsJson()) as MapInfo[]);
  } catch (e) {
    console.warn('maps unavailable:', e);
  }
  const savedMap = readSavedMap();
  if (getMaps().length) {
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
  audioBoot().catch((e) => console.warn('audio boot:', e));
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
    cars: () => getManifest(),
    selectedCar: () => selectedCarKey(),
    carLoaded: (k: number) => isCarLoaded(k),
    selectCar,
    info: () => wasmInfo(),
    hud: () => JSON.parse(wasmHudJson()),
    events: () => JSON.parse(wasmEventsJson()),
    dbg: () => JSON.parse(wasmDbgJson()),
    start: startRace,
    toMenu,
    pause: pauseRace,
    resume: resumeRace,
    setInput: (steer: number, nitro: boolean, brake: boolean) => wasmSetInput(steer, nitro, brake),
    frame: (dt: number) => wasmFrame(dt),
    fastForward: (s: number) => wasmFastForward(s),
    stats: () => ({ fps, frames, ui: state.ui, size: [canvas.width, canvas.height] }),
    best: (id?: number) => readBest(id ?? getCurrentMapId()),
    splits: () => getSplitTimes(),
    maps: () => getMaps(),
    map: () => getCurrentMapId(),
    minimap: () => {
      const hud = getLastHud();
      return { ...minimapInfo(), s: hud.s ?? null, d: hud.d ?? null };
    },
    selectMap: (id: number) => {
      if (state.ui === 'menu') applyMap(id);
    },
    openMaps,
    closeMaps,
    rampMarks: () => [...el.progressTrack.querySelectorAll<HTMLElement>('.ramp-mark')].map((n) => n.style.left),
    tilt: () => tiltState(),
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
    // ---- modular architecture additions ----
    audio: () => audioDebug(),
    setSound: (muted: boolean) => setMuted(muted),
    uiCue,
    plugins: () => JSON.parse(wasmPluginsJson()),
    settings: () => JSON.parse(wasmSettingsJson()),
    // ---- hub / garage / player ----
    coins: () => readCoins(),
    grantCoins: (n: number) => {
      addCoins(n);
      syncMenuUi();
      return readCoins();
    },
    openGarage,
    closeGarage,
    garage: () => garageState(),
    buy: () => buyOrSelect(),
    upgrades: () => readBook(),
    upgrade: (axis: UpgradeKey) => tryUpgrade(axis),
    paints: () => readPaints(),
    applyPaints: () => applyStoredPaints(),
    rims: () => readRims(),
    applyRims: () => applyStoredRims(),
    tour: () => tourStats(),
    tuning: () => {
      const m = getManifest();
      const sel = selectedCarKey();
      for (const b of m?.bases ?? []) {
        const car = b.cars.find((c) => c.key === sel);
        if (car) return tunedCar(car, sel);
      }
      return null;
    },
    player: () => playerState(),
    playerToggle,
    playerNext,
    playerPrev,
    playerSeek,
  };
  requestAnimationFrame((t) => {
    last = t;
    requestAnimationFrame(loop);
  });
}

setupTelegram({
  applyResize,
  onBack,
  onDeactivate: () => {
    if (state.ui === 'race') pauseRace();
    clearInputs();
  },
});
initInput({ onEscape: handleEscape });
syncBackButton();
if (!inTelegram) syncView();
boot().catch(fatal);
