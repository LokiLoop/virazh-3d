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
  wasmLoadTextures,
  wasmMapsJson,
  wasmResize,
  wasmSeedInfoJson,
  wasmSetFx,
  wasmSetInput,
  wasmSetQuality,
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
import { initHub, openHub, closeHub, refreshDailyChip } from './hub';
import {
  PASS_TIERS,
  SHOP,
  buildReplay,
  buyItemWithCoins,
  claimMission,
  claimTier,
  currentGhost,
  dailyScope,
  dailySeed,
  dailyState,
  decodeChallenge,
  encodeChallenge,
  eventById,
  eventScope,
  importReplay,
  missionProgress,
  metricsSummary,
  ownedItems,
  parseLaunch,
  parseReplay,
  parseSeedInvite,
  readCommunity,
  readGhost,
  readSeason,
  readSettings,
  resolveQuality,
  seasonInfo,
  seedInvite,
  seedScope,
  recordGhostSample,
  startSession,
  trackMetric,
  weeklyScope,
  weeklySeed,
  weeklyState,
  writeSettings,
  type Settings,
} from './meta';
import { clearInputs, computeInput, initInput, tiltState } from './input';
import {
  applyMap,
  applySeedTrack,
  applyStoredPaints,
  applyStoredRims,
  buyOrSelect,
  closeGarage,
  closeMaps,
  garageState,
  getCurrentMapId,
  getCurrentSeed,
  getManifest,
  getMaps,
  initMaps,
  isCarLoaded,
  loadCars,
  mapInfo,
  openGarage,
  openMaps,
  progressionState,
  selectedCarBrief,
  selectedCarKey,
  testSelectCar,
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
  API_URL,
  adsgramBlockId,
  botUsername,
  createStarsInvoice,
  fetchLeaderboard,
  fetchOwned,
  onlineAuth,
  onlineBootstrap,
  onlineConfigured,
  refreshOnlineConfig,
  runtimeConfig,
  serverConfigured,
  submitRun,
  syncOwned,
} from './online';
import { AD_DAILY_LIMIT, AD_REWARD_COINS, adsAvailable, readAdsState, watchRewardedAd } from './ads';
import {
  getLastHud,
  getLastSummary,
  getSplitTimes,
  handleEscape,
  handleEvent,
  hideOnboarding,
  onboardingDone,
  pauseRace,
  resumeRace,
  setUi,
  showOnboarding,
  startRace,
  syncFxButtons,
  toMenu,
  tickRaceEvent,
  togglePhoto,
  updateHud,
} from './ui';
import './style.css';

// ---------- layout ----------
function applyResize() {
  syncView();
  const rotated = document.body.classList.contains('force-land');
  const w = rotated ? window.innerHeight : window.innerWidth;
  const h = rotated ? window.innerWidth : window.innerHeight;
  let dpr = Math.min(window.devicePixelRatio || 1, 2) * resolveQuality(readSettings()).scale;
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

// ---------- quality / accessibility settings ----------
// HD graphics lives in a separate Vite chunk and is imported only when the user opts in.
let hdChunk: typeof import('./hd-graphics') | null = null;
let hdRequest = 0;

async function applyHdGraphics(want: boolean, baseQuality: number) {
  const req = ++hdRequest;
  if (!want) {
    document.body.classList.remove('hd-graphics');
    if (hdChunk) hdChunk.setHdGraphics(false);
    wasmSetQuality(baseQuality);
    return;
  }
  if (!hdChunk) {
    try {
      hdChunk = await import('./hd-graphics');
    } catch (e) {
      console.warn('hd graphics chunk:', e);
      return;
    }
  }
  if (req !== hdRequest) return;
  document.body.classList.add('hd-graphics');
  hdChunk.setHdGraphics(true);
}

function applySettings() {
  const s = readSettings();
  document.body.classList.toggle('reduce-shake', s.reduceShake);
  document.body.classList.toggle('reduce-flash', s.reduceFlash);
  document.body.dataset.controls = s.controls;
  document.body.dataset.ctlSize = s.controlsSize;
  document.body.classList.toggle('hide-minimap', !s.hudMinimap);
  document.body.classList.toggle('hide-race-player', !s.hudPlayer);
  document.body.classList.toggle('hide-hud-tags', !s.hudTags);
  document.body.classList.toggle('hide-hud-hints', !s.hudHints);
  const baseQuality = resolveQuality(s).rust;
  try {
    wasmSetFx(s.reduceShake);
    wasmSetQuality(baseQuality);
  } catch (e) {
    console.warn('settings wasm:', e);
  }
  void applyHdGraphics(s.hd, baseQuality);
  applyResize();
  syncFxButtons();
}

// ---------- race mode launchers ----------
function finishUiToRace() {
  if (state.hubOpen) closeHub(false);
  if (state.onboarding) hideOnboarding();
  if (state.photo) togglePhoto();
}

function startDaily() {
  finishUiToRace();
  const seed = dailySeed();
  const info = applySeedTrack(seed);
  state.raceMode = 'daily';
  state.raceEvent = null;
  state.raceScope = dailyScope();
  state.raceSeed = seed;
  state.trackLength = info?.length ?? 0;
  startRace();
}

function startWeekly() {
  finishUiToRace();
  const seed = weeklySeed();
  const info = applySeedTrack(seed);
  state.raceMode = 'weekly';
  state.raceEvent = null;
  state.raceScope = weeklyScope();
  state.raceSeed = seed;
  state.trackLength = info?.length ?? 0;
  startRace();
}

function startSeed(seed: number) {
  finishUiToRace();
  const s = seed >>> 0;
  const info = applySeedTrack(s);
  state.raceMode = 'seed';
  state.raceEvent = null;
  state.raceScope = seedScope(s);
  state.raceSeed = s;
  state.trackLength = info?.length ?? 0;
  startRace();
}

function startEvent(id: string) {
  const ev = eventById(id);
  if (!ev) return;
  finishUiToRace();
  applyMap(ev.map);
  state.raceMode = 'event';
  state.raceEvent = ev.id;
  state.raceScope = eventScope(ev.id);
  state.raceSeed = null;
  state.challenge = null;
  state.trackLength = 0;
  startRace();
}

/** Accepts a challenge/seed code from URL, Telegram start_param or hub input. */
function acceptChallenge(rawCode: string): { ok: boolean; kind: 'challenge' | 'seed' | null } {
  const code = rawCode.trim();
  const seed = parseSeedInvite(code);
  if (seed !== null) {
    startSeed(seed);
    return { ok: true, kind: 'seed' };
  }
  const c = decodeChallenge(code);
  if (!c) return { ok: false, kind: null };
  finishUiToRace();
  trackMetric('challengeOpens');
  if (c.map >= 0 && c.map < getMaps().length) {
    applyMap(c.map);
    state.raceMode = 'challenge';
    state.raceEvent = null;
    state.challenge = { code: c.code, map: c.map, seed: null, time: c.time, ghost: c.samples };
    state.raceScope = 'challenge:' + c.code.slice(0, 60);
    state.raceSeed = null;
    state.trackLength = 0;
  } else {
    return { ok: false, kind: null };
  }
  startRace();
  return { ok: true, kind: 'challenge' };
}

// ---------- main loop ----------
let last = 0;
let frames = 0;
let fps = 0;
let fpsAcc = 0;
let fpsFrames = 0;
const frameMs: number[] = [];
function recordFrameMs(ms: number) {
  if (!(ms > 0) || ms > 2000) return;
  frameMs.push(ms);
  if (frameMs.length > 400) frameMs.shift();
}
function framePercentile(p: number): number {
  if (!frameMs.length) return 0;
  const sorted = [...frameMs].sort((a, b) => a - b);
  return +sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * p))].toFixed(2);
}

function loop(now: number) {
  const dt = last ? now - last : 16.67;
  last = now;
  frames++;
  if (dt > 0 && dt < 500) {
    fpsAcc += dt;
    fpsFrames++;
    recordFrameMs(dt);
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
      let hud = JSON.parse(wasmHudJson()) as Hud;
      if (tickRaceEvent(hud)) hud = JSON.parse(wasmHudJson()) as Hud;
      recordGhostSample(hud);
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
  if (state.onboarding) hideOnboarding();
  else if (state.hubOpen) closeHub();
  else if (state.mapsOpen) closeMaps();
  else if (state.garageOpen) closeGarage();
  else if (state.photo) togglePhoto();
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
  const texP = fetch(new URL('./assets/tex/detail.bin', document.baseURI))
    .then((r) => (r.ok ? r.arrayBuffer() : null))
    .catch(() => null);
  await init({ module_or_path: new URL('./wasm/virazh_bg.wasm', import.meta.url) });
  const t1 = performance.now();
  let propsModels = 0;
  try {
    const tb = await texP;
    if (tb) wasmLoadTextures(new Uint8Array(tb));
  } catch (e) {
    console.warn('detail textures unavailable:', e);
  }
  try {
    const pb = await propsP;
    if (pb) propsModels = wasmLoadProps(new Uint8Array(pb));
  } catch (e) {
    console.warn('sculta props unavailable:', e);
  }
  await startGame(canvas);
  const t2 = performance.now();
  startSession();
  try {
    applySettings();
  } catch (e) {
    console.warn('settings apply:', e);
  }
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
  window.addEventListener('virazh:settings', applySettings);
  window.addEventListener('virazh:onboarding', () => {
    if (state.ui === 'menu') showOnboarding();
  });
  window.addEventListener('virazh:shop-changed', () => {
    syncMenuUi();
  });
  window.addEventListener('virazh:owned-changed', () => {
    syncMenuUi();
    window.dispatchEvent(new CustomEvent('virazh:shop-changed'));
  });
  window.addEventListener('keydown', (e) => {
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
    if ((e.key === 'p' || e.key === 'P' || e.key === 'з' || e.key === 'З') && (state.ui === 'race' || state.ui === 'paused')) {
      e.preventDefault();
      togglePhoto();
    }
  });
  initHub({
    startDaily,
    startWeekly,
    startSeed,
    startEvent,
    startChallenge: (code) => {
      const res = acceptChallenge(code);
      if (!res.ok) trackMetric('challengeBad');
    },
    applySettings,
    refreshMenu: () => {
      syncMenuUi();
      window.dispatchEvent(new CustomEvent('virazh:shop-changed'));
    },
    currentReplay: () => {
      const s = getLastSummary();
      const samples = currentGhost();
      if (!s || samples.length < 2) return null;
      return {
        map: state.challenge?.map ?? (state.raceMode === 'sprint' ? getCurrentMapId() : 0),
        seed: state.raceSeed,
        time: s.time,
        scope: s.scope,
        mode: s.mode,
        samples,
      };
    },
  });
  hide(el.loading);
  setUi('menu');
  refreshDailyChip();
  void onlineBootstrap().catch(() => null);
  (window as unknown as Record<string, unknown>).__virazh = {
    ready: true,
    wasmMs: t1 - t0,
    gpuMs: t2 - t1,
    carsMs: t3 - t2,
    propsModels,
    cars: () => getManifest(),
    selectedCar: () => selectedCarKey(),
    carLoaded: (k: number) => isCarLoaded(k),
    selectCar: testSelectCar,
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
    /** Test hook: drives event timers/elimination ticks (same call the render loop makes). */
    tickEvent: () => {
      try {
        return tickRaceEvent(JSON.parse(wasmHudJson()) as Hud);
      } catch {
        return false;
      }
    },
    /** Test hook: feeds current HUD into the ghost recorder (same call the render loop makes). */
    sampleGhost: () => {
      try {
        recordGhostSample(JSON.parse(wasmHudJson()) as Hud);
      } catch {
        /* ignore */
      }
    },
    stats: () => ({ fps, frames, ui: state.ui, size: [canvas.width, canvas.height], frameP50: framePercentile(0.5), frameP95: framePercentile(0.95) }),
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
    // ---- P0-P3: modes, meta, settings, share, photo ----
    startDaily,
    startWeekly,
    startSeed,
    startEvent,
    acceptChallenge,
    challenge: (code: string) => acceptChallenge(code),
    launch: (search?: string, startParam?: string) =>
      parseLaunch(search ?? location.search, startParam ?? tgStartParam()),
    daily: () => ({ seed: dailySeed(), state: dailyState(), scope: dailyScope() }),
    weekly: () => ({ seed: weeklySeed(), state: weeklyState(), scope: weeklyScope() }),
    seedInfo: (seed?: number) => {
      try {
        return JSON.parse(wasmSeedInfoJson((seed ?? getCurrentSeed()) >>> 0));
      } catch {
        return { id: seed ?? getCurrentSeed(), name: 'Трасса сообщества', length: 0, biome: '', accent: '#2de2ff' };
      }
    },
    currentSeed: getCurrentSeed,
    ghost: (scope?: string) => readGhost(scope ?? state.raceScope),
    share: () => {
      const s = getLastSummary();
      if (s) openHub('share', s);
      return !!s;
    },
    openHub: (kind: string) => openHub(kind as Parameters<typeof openHub>[0], getLastSummary() ?? undefined),
    closeHub,
    metrics: () => metricsSummary(),
    options: () => readSettings(),
    hd: () => ({ enabled: readSettings().hd, loaded: !!hdChunk, active: document.body.classList.contains('hd-graphics') }),
    setSetting: (patch: Partial<Settings>) => {
      writeSettings({ ...readSettings(), ...patch });
      applySettings();
      return readSettings();
    },
    missions: () => missionProgress(),
    missionClaim: (id: string) => claimMission(id),
    season: () => ({ info: seasonInfo(), state: readSeason(), tiers: PASS_TIERS }),
    tierClaim: (tier: number) => claimTier(tier),
    shop: () => ({ coins: readCoins(), owned: ownedItems(), items: SHOP }),
    buyItem: (id: string) => {
      const ok = buyItemWithCoins(id);
      if (ok) {
        syncMenuUi();
        window.dispatchEvent(new CustomEvent('virazh:shop-changed'));
      }
      return ok;
    },
    photo: () => togglePhoto(),
    isPhoto: () => state.photo,
    summary: () => getLastSummary(),
    replay: () => ({ summary: getLastSummary(), ghost: currentGhost() }),
    onboard: () => showOnboarding(),
    onboardingDone: () => onboardingDone(),
    hideOnboarding,
    closingHub: () => closeHub(),
    seedInvite,
    codec: {
      encode: encodeChallenge,
      decode: decodeChallenge,
      parseSeedInvite,
      parseLaunch,
      buildReplay,
      parseReplay,
      importReplay,
    },
    community: () => readCommunity(),
    online: {
      apiUrl: API_URL,
      configured: onlineConfigured,
      serverConfigured,
      config: runtimeConfig,
      botUsername,
      adsBlockId: adsgramBlockId,
      refreshConfig: refreshOnlineConfig,
      authState: () => {
        try {
          return JSON.parse(localStorage.getItem('virazh3d.auth') || 'null');
        } catch {
          return null;
        }
      },
      auth: onlineAuth,
      bootstrap: onlineBootstrap,
      submit: submitRun,
      board: fetchLeaderboard,
      owned: fetchOwned,
      syncOwned,
      invoice: createStarsInvoice,
    },
    ads: {
      available: adsAvailable,
      state: readAdsState,
      watch: watchRewardedAd,
      reward: AD_REWARD_COINS,
      limit: AD_DAILY_LIMIT,
    },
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
    progress: () => progressionState(),
    selectedBrief: () => selectedCarBrief(),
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
  // Launch routing: deep link / Telegram startapp -> challenge or seed; daily/weekly flags.
  try {
    const launch = parseLaunch(location.search, tgStartParam());
    if (launch.challenge) {
      const res = acceptChallenge(launch.challenge.code);
      if (!res.ok) showOnboarding();
    } else if (launch.seed !== null) startSeed(launch.seed);
    else if (launch.daily) startDaily();
    else if (launch.weekly) startWeekly();
    else if (!onboardingDone()) showOnboarding();
  } catch (e) {
    console.warn('launch routing:', e);
  }
  requestAnimationFrame((t) => {
    last = t;
    requestAnimationFrame(loop);
  });
}

function tgStartParam(): string {
  const wa = tg as unknown as { initDataUnsafe?: { start_param?: string } } | undefined;
  return wa?.initDataUnsafe?.start_param ?? '';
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
