// Menu systems: hub (car card, coins), track select overlay and the garage screen.

import {
  wasmLoadCar,
  wasmSeedInfoJson,
  wasmSelectMap,
  wasmSelectSeedTrack,
  wasmSetLineup,
  wasmSetNeon,
  wasmSetPaint,
  wasmSetRim,
  wasmSetShowroom,
  wasmSetTuning,
  type BaseInfo,
  type CarInfo,
  type CarManifest,
  type CarStats,
  type MapInfo,
  type SeedInfo,
} from './api';
import { uiCue } from './audio';
import { el, fmtTime, hide, setText, show } from './dom';
import { loadCurrentShape, loadMapShape } from './minimap';
import {
  SHOP,
  cacheSeedInfo,
  mapScope,
  neonOf,
  ownsItem,
  readNeon,
  seedInfo,
  seedScope,
  setNeon,
  type ShopItem,
} from './meta';
import { linearRgb, PAINTS, paintOf, paintRgb, readPaints, setPaint } from './paint';
import { RIMS, readRims, rimOf, rimRgb, setRim } from './rims';
import { state } from './state';
import {
  readBest,
  readCoins,
  readGarage,
  readSavedCar,
  saveCar,
  saveMap,
  spendCoins,
  starsForPlace,
  writeGarage,
} from './storage';
import { setBackVisible } from './telegram';
import {
  MAX_LEVEL,
  UPGRADE_KEYS,
  UPGRADE_LABELS,
  buyUpgrade,
  levelOf,
  levelsOf,
  performanceRating,
  readBook,
  tunedCar,
  tunedStats,
  upgradeCost,
  type UpgradeKey,
  type UpgradeLevels,
} from './upgrades';
import { MAP_COUNT, STAR_REWARDS, baseNeed, baseUnlocked, claimedStarTiers, driverStars, nextStarReward } from './progression';

let maps: MapInfo[] = [];
let currentMapId = 0;
let mapsReturnFocus: HTMLElement | null = null;

export const getMaps = () => maps;
export const getCurrentMapId = () => currentMapId;

const mapTitle = (m: MapInfo) => `${m.length} М`;
const BIOME_LABEL: Record<string, string> = {
  'sunset-coast': 'ЗАКАТНОЕ ПОБЕРЕЖЬЕ', 'neon-city': 'НЕОНОВЫЙ ГОРОД', 'ice-pass': 'ЛЕДЯНОЙ ПЕРЕВАЛ',
  'coral-reef': 'КОРАЛЛОВЫЙ РИФ', 'obsidian-dunes': 'ОБСИДИАНОВЫЕ ДЮНЫ', 'storm-cape': 'ГРОЗОВОЙ МЫС',
  'amethyst-wastes': 'АМЕТИСТОВЫЕ ПУСТОШИ', 'ceres-harbor': 'ГАВАНЬ ЦЕРЕРЫ', 'silicon-hills': 'КРЕМНИЕВЫЕ СОПКИ',
  'emerald-rift': 'ИЗУМРУДНЫЙ РАЗЛОМ', 'polar-storm': 'ПОЛЯРНЫЙ ШТОРМ', 'alps': 'АЛЬПЫ',
  'barcelona': 'БАРСЕЛОНА', 'great-wall': 'ВЕЛИКАЯ СТЕНА', 'dubai': 'ДУБАЙ', 'guiana': 'ГВИАНА',
  'iceland': 'ИСЛАНДИЯ', 'london': 'ЛОНДОН', 'monaco': 'МОНАКО', 'nevada': 'НЕВАДА',
  'san-diego': 'САН-ДИЕГО', 'venice': 'ВЕНЕЦИЯ', 'tokyo': 'ТОКИО', 'monza-park': 'ПАРК МОНЦЫ',
  'ardennes': 'АРДЕННЫ', 'brazil-plateau': 'БРАЗИЛЬСКОЕ ПЛАТО', 'styria': 'ШТИРИЯ', 'north-sea-dunes': 'ДЮНЫ СЕВЕРНОГО МОРЯ',
};
export const mapInfo = (id: number) => maps.find((m) => m.id === id) ?? null;

const starStr = (n: number) => '★'.repeat(Math.max(0, Math.min(3, n))) + '☆'.repeat(Math.max(0, 3 - Math.max(0, Math.min(3, n))));

/** World Tour progress across all maps: stars (max 3 per track) and podiums. */
export function tourStats() {
  let stars = 0;
  let cleared = 0;
  for (const m of maps) {
    const b = readBest(m.id);
    const s = b ? starsForPlace(b.place) : 0;
    stars += s;
    if (s > 0) cleared++;
  }
  return { stars, max: maps.length * 3, cleared, tracks: maps.length };
}

export function renderBest() {
  if (state.raceSeed !== null) {
    const g = seedInfo(state.raceSeed);
    el.menuBest.classList.remove('hidden');
    el.menuBest.innerHTML = `<span>ТРАССА СООБЩЕСТВА <b>#${state.raceSeed}</b></span><span>${g ? `${Math.round(g.length)} М` : ''}</span><span>МОНЕТЫ <b>${readCoins()}</b></span>`;
    return;
  }
  const b = readBest(currentMapId);
  if (!b) {
    el.menuBest.classList.add('hidden');
    return;
  }
  el.menuBest.classList.remove('hidden');
  el.menuBest.innerHTML = `<span>РЕКОРД <b>${fmtTime(b.time)}</b></span><span>МЕСТО <b>${b.place}</b><i class="best-stars" aria-label="Звёзды: ${starsForPlace(b.place)} из 3">${starStr(starsForPlace(b.place))}</i></span><span>МОНЕТЫ <b>${readCoins()}</b></span>`;
}

function renderMapButton() {
  if (state.raceSeed !== null) {
    const info = seedInfo(state.raceSeed);
    const length = info?.length ?? state.trackLength;
    setText(el.mapName, info?.name ?? 'Трасса сообщества');
    setText(el.mapMeta, length ? `${Math.round(length)} М` : 'SEED');
    if (el.mapStage) setText(el.mapStage, 'SEED');
    const accent = info?.accent ?? '#2de2ff';
    el.btnMaps.style.setProperty('--map-accent', accent);
    el.btnTrack.style.setProperty('--map-accent', accent);
    document.documentElement.style.setProperty('--map-accent', accent);
    return;
  }
  const m = mapInfo(currentMapId) ?? maps[0];
  if (!m) return;
  setText(el.mapName, m.name);
  setText(el.mapMeta, mapTitle(m));
  if (el.mapStage) setText(el.mapStage, String(m.id + 1).padStart(2, '0'));
  el.btnMaps.style.setProperty('--map-accent', m.accent);
  el.btnTrack.style.setProperty('--map-accent', m.accent);
  document.documentElement.style.setProperty('--map-accent', m.accent);
}

let currentSeed = 0;
export const getCurrentSeed = () => currentSeed;

/** Selects a deterministic seed track and resets the active race scope to it. */
export function applySeedTrack(seed: number): SeedInfo | null {
  const s = seed >>> 0;
  wasmSelectSeedTrack(s);
  let info: SeedInfo | null = null;
  try {
    info = JSON.parse(wasmSeedInfoJson(s)) as SeedInfo;
    cacheSeedInfo(info);
  } catch (e) {
    console.warn('seed info unavailable:', e);
  }
  currentSeed = s;
  state.raceSeed = s;
  state.raceScope = seedScope(s);
  if (state.raceMode !== 'daily' && state.raceMode !== 'weekly') state.raceMode = 'seed';
  state.trackLength = info?.length ?? 0;
  loadCurrentShape();
  renderMapButton();
  renderBest();
  return info;
}

function renderMaps() {
  const ts = tourStats();
  if (el.mapsKicker) setText(el.mapsKicker, `МИРОВОЙ ТУР · ${maps.length} ТРАССЫ · ★ ${ts.stars}/${ts.max}`);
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
    const stars = best ? starsForPlace(best.place) : 0;
    const top = document.createElement('span');
    top.className = 'map-top';
    const idx = document.createElement('span');
    idx.className = 'map-idx';
    idx.textContent = String(m.id + 1).padStart(2, '0');
    const st = document.createElement('span');
    st.className = `map-stars${stars > 0 ? ' has' : ''}`;
    st.textContent = starStr(stars);
    st.setAttribute('aria-label', `Звёзды: ${stars} из 3`);
    top.append(idx, st);
    const name = document.createElement('b');
    name.className = 'map-name';
    name.textContent = m.name;
    const tag = document.createElement('small');
    tag.className = 'map-tagline';
    tag.textContent = m.tagline;
    const foot = document.createElement('span');
    foot.className = 'map-foot';
    const meta = document.createElement('span');
    meta.className = 'map-biome';
    meta.textContent = `${mapTitle(m)} · ${BIOME_LABEL[m.biome] ?? m.biome.toUpperCase()}`;
    foot.append(meta);
    if (best) {
      const rec = document.createElement('em');
      rec.textContent = `РЕКОРД ${fmtTime(best.time)}`;
      foot.append(rec);
    }
    card.append(top, name, tag, foot);
    card.addEventListener('click', () => selectMap(m.id));
    el.mapsGrid.append(card);
  }
}

export function syncBackButton() {
  setBackVisible(state.mapsOpen || state.garageOpen || state.hubOpen || state.onboarding || state.ui === 'race' || state.ui === 'paused' || state.ui === 'finish');
}

export function applyMap(id: number, announce = false) {
  const m = mapInfo(id) ?? maps[0];
  if (!m) return;
  currentMapId = m.id;
  currentSeed = 0;
  state.raceSeed = null;
  state.raceMode = 'sprint';
  state.raceEvent = null;
  state.raceScope = mapScope(m.id);
  state.challenge = null;
  saveMap(m.id);
  wasmSelectMap(m.id);
  loadMapShape(m.id);
  renderMapButton();
  renderBest();
  if (announce) renderMaps();
}

function selectMap(id: number) {
  if (id === currentMapId) {
    closeMaps();
    return;
  }
  uiCue('click');
  applyMap(id);
  closeMaps();
}

function setMapsExpanded(on: boolean) {
  for (const btn of [el.btnMaps, el.btnTrack]) {
    if (btn) btn.setAttribute('aria-expanded', String(on));
  }
}

function openMaps() {
  if (state.ui !== 'menu' || state.garageOpen || !maps.length) return;
  uiCue('click');
  mapsReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : el.btnMaps;
  renderMaps();
  state.mapsOpen = true;
  show(el.maps);
  setMapsExpanded(true);
  syncBackButton();
  const target = el.mapsGrid.querySelector<HTMLElement>('.map-card.on') ?? el.mapsGrid.querySelector<HTMLElement>('.map-card');
  target?.focus();
}

function closeMaps(restoreFocus = true) {
  if (!state.mapsOpen) return;
  state.mapsOpen = false;
  hide(el.maps);
  setMapsExpanded(false);
  syncBackButton();
  if (restoreFocus) (mapsReturnFocus ?? el.btnMaps).focus();
  mapsReturnFocus = null;
}

el.btnMaps.addEventListener('click', openMaps);
el.btnTrack?.addEventListener('click', openMaps);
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
  const focusables = [...el.maps.querySelectorAll<HTMLElement>('button:not([disabled])')];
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
// The starter (first car of the first base) is free; all other cars are bought with coins.
function carPrice(car: CarInfo): number {
  const starter = manifest?.bases[0]?.cars[0]?.key;
  return car.key === starter ? 0 : car.price;
}
let manifest: CarManifest | null = null;
const carByKey = new Map<number, CarInfo>();
const baseByKey = new Map<number, BaseInfo>();
const owned = new Set<number>();
const carLoaded = new Set<number>();
const carLoading = new Set<number>();
const carJobs = new Map<number, Promise<void>>();
const prefetchingBases = new Map<string, boolean>();
const chipByBase = new Map<string, HTMLButtonElement>();
const modelBtnByKey = new Map<number, HTMLButtonElement>();
let selectedKey = 0;
let previewKey = 0;
let activeBaseId = '';
let modelsBaseId = '';
let garageReturnFocus: HTMLElement | null = null;
let lineupCancel = 0;
let showroomKey = -1;
type GarageTab = 'performance' | 'nitro' | 'tuning' | 'paint' | 'rims' | 'neon';
let activeTab: GarageTab = 'performance';

export const selectedCarKey = () => selectedKey;
export const isCarLoaded = (k: number) => carLoaded.has(k);
export const getManifest = () => manifest;
export const garageState = () => {
  const stars = driverStars();
  return {
    open: state.garageOpen,
    base: activeBaseId,
    selected: selectedKey,
    preview: previewKey,
    owned: [...owned].sort((a, b) => a - b),
    coins: readCoins(),
    stars,
    locked: !baseUnlocked(baseByKey.get(previewKey)?.id ?? '', stars),
  };
};

export type CarBrief = { key: number; id: string; name: string; class: string; base: string; pr: number; price: number };
export function selectedCarBrief(): CarBrief {
  const car = carByKey.get(selectedKey);
  if (!car) return { key: selectedKey, id: '', name: '', class: '', base: '', pr: 0, price: 0 };
  return {
    key: car.key,
    id: car.id,
    name: car.name,
    class: car.class,
    base: baseByKey.get(car.key)?.id ?? '',
    pr: performanceRating(car.stats, levelsOf(readBook(), car.key)),
    price: carPrice(car),
  };
}

export function progressionState() {
  const stars = driverStars();
  return {
    stars,
    maxStars: MAP_COUNT * 3,
    bases: (manifest?.bases ?? []).map((b) => ({
      id: b.id,
      name: b.name,
      need: baseNeed(b.id),
      unlocked: stars >= baseNeed(b.id),
      cars: b.cars.length,
    })),
    rewards: STAR_REWARDS,
    claimed: claimedStarTiers(),
    nextReward: nextStarReward(stars),
    owned: [...owned].sort((a, b) => a - b),
    selected: selectedCarBrief(),
    coins: readCoins(),
  };
}

const STAT_LABELS: [keyof CarStats, string][] = [
  ['speed', 'СКОРОСТЬ'],
  ['accel', 'РАЗГОН'],
  ['handling', 'УПРАВЛ.'],
  ['nitro', 'НИТРО'],
];

const fmtCoins = (n: number) => n.toLocaleString('ru-RU');
const fmtPrice = (p: number) => (p <= 0 ? 'СТАРТ' : `${fmtCoins(p)} МОНЕТ`);

function renderCoins() {
  const txt = fmtCoins(readCoins());
  setText(el.menuCoins, txt);
  setText(el.garageCoins, txt);
}

function renderSelectedCar() {
  const car = carByKey.get(selectedKey);
  if (!car) return;
  setText(el.menuCarName, car.name);
  setText(el.menuCarClass, car.class);
  const levels = levelsOf(readBook(), car.key);
  if (el.menuCarPr) setText(el.menuCarPr, `PR ${performanceRating(car.stats, levels)}`);
  el.menuCarCard.style.setProperty('--car-accent', baseByKey.get(car.key)?.accent ?? 'var(--orange)');
  const tuned = tunedStats(car.stats, levels);
  const sig = `${car.key}:${UPGRADE_KEYS.map((k) => levelOf(levels, k)).join('')}`;
  if (el.menuCarStats.dataset.for !== sig) {
    el.menuCarStats.dataset.for = sig;
    el.menuCarStats.innerHTML = STAT_LABELS.map(([k, label]) => {
      const v = Math.max(1, tuned[k]);
      return `<span class="cs-stat" title="${label}" aria-label="${label} ${v.toFixed(1)}"><i style="width:${(Math.min(5, v) / 5) * 100}%"></i></span>`;
    }).join('');
  }
}

/** Pushes the selected car's tuned multipliers into the Rust physics. */
function applySelectedTuning() {
  const car = carByKey.get(selectedKey);
  if (!car) return;
  const t = tunedCar(car, selectedKey);
  wasmSetTuning(t.speed, t.accel, t.handling, t.nitro, t.brake);
}

function pushPaint(key: number, id: string) {
  const rgb = paintRgb(id);
  if (rgb) wasmSetPaint(key, rgb[0], rgb[1], rgb[2], 1.0);
  else wasmSetPaint(key, 0, 0, 0, 0);
}

export function applyStoredPaints() {
  for (const [k, id] of Object.entries(readPaints())) {
    const key = Number(k);
    if (Number.isFinite(key)) pushPaint(key, id);
  }
}

function choosePaint(id: string) {
  const def = PAINTS.find((p) => p.id === id);
  if (def?.premium && !ownsItem('paint:' + id)) {
    uiCue('deny');
    window.dispatchEvent(new CustomEvent('virazh:open-shop', { detail: { item: 'paint:' + id } }));
    return;
  }
  setPaint(previewKey, id);
  pushPaint(previewKey, id);
  uiCue(id === 'stock' ? 'click' : 'confirm');
  renderPaints();
}

function neonItem(id: string): ShopItem | undefined {
  return SHOP.find((s) => s.kind === 'neon' && s.id === id);
}

function pushNeon(key: number, id: string) {
  const item = neonItem(id);
  const rgb = item ? linearRgb(item.hex) : null;
  if (rgb) wasmSetNeon(key, rgb[0], rgb[1], rgb[2], 0.85);
  else wasmSetNeon(key, 0, 0, 0, 0);
}

export function applyStoredNeon() {
  for (const [k, id] of Object.entries(readNeon())) {
    const key = Number(k);
    if (Number.isFinite(key)) pushNeon(key, id);
  }
}

function chooseNeon(id: string) {
  if (id !== 'neon:none' && !ownsItem(id)) {
    uiCue('deny');
    window.dispatchEvent(new CustomEvent('virazh:open-shop', { detail: { item: id } }));
    return;
  }
  setNeon(previewKey, id);
  pushNeon(previewKey, id);
  uiCue(id === 'neon:none' ? 'click' : 'confirm');
  renderNeon();
}

function pushRim(key: number, id: string) {
  const rgb = rimRgb(id);
  if (rgb) wasmSetRim(key, rgb[0], rgb[1], rgb[2], 1.0);
  else wasmSetRim(key, 0, 0, 0, 0);
}

export function applyStoredRims() {
  for (const [k, id] of Object.entries(readRims())) {
    const key = Number(k);
    if (Number.isFinite(key)) pushRim(key, id);
  }
}

function chooseRim(id: string) {
  setRim(previewKey, id);
  pushRim(previewKey, id);
  uiCue(id === 'stock' ? 'click' : 'confirm');
  renderRims();
}

/** Keeps the 3D showroom turntable in sync with the previewed car while the garage is open. */
function syncShowroom() {
  if (!state.garageOpen) return;
  if (showroomKey === previewKey) return;
  showroomKey = previewKey;
  wasmSetShowroom(previewKey);
  const car = carByKey.get(previewKey);
  if (car && !carLoaded.has(car.key)) loadCarAsset(car).catch(() => {});
}

// ---------- upgrade UI ----------
const paneOf: Record<UpgradeKey, GarageTab> = {
  speed: 'performance',
  accel: 'performance',
  handling: 'performance',
  nitro: 'nitro',
  brake: 'tuning',
};
const COSMETIC_PANES: { tab: GarageTab; title: string; note: string; swatches?: string[] }[] = [];

function buildUpgradeUi() {
  if (el.garagePanes) {
    for (const axis of UPGRADE_KEYS) {
      const pane = el.garagePanes.querySelector<HTMLElement>(`[data-pane="${paneOf[axis]}"]`);
      if (!pane || pane.querySelector(`[data-axis="${axis}"]`)) continue;
      const row = document.createElement('div');
      row.className = 'upg-row';
      row.dataset.axis = axis;
      const pips = Array.from({ length: MAX_LEVEL }, () => '<i></i>').join('');
      row.innerHTML =
        `<div class="upg-head"><span class="upg-name">${UPGRADE_LABELS[axis]}</span><span class="upg-lv">УР. 0/${MAX_LEVEL}</span></div>` +
        `<div class="upg-control"><span class="upg-pips">${pips}</span><button class="upg-btn" type="button"></button></div>`;
      row.querySelector<HTMLButtonElement>('.upg-btn')!.addEventListener('click', () => tryUpgrade(axis));
      pane.append(row);
    }
    const paintPane = el.garagePanes.querySelector<HTMLElement>('[data-pane="paint"]');
    if (paintPane && !paintPane.dataset.built) {
      paintPane.dataset.built = '1';
      paintPane.innerHTML =
        `<div class="paint-note"><b>КУЗОВНЫЕ КРАСКИ</b><span>Лак меняет цвет кузова в шоуруме и на трассе</span></div>` +
        `<div class="paint-grid" role="group" aria-label="Краски кузова">${PAINTS.map(
          (p) =>
            `<button class="paint-btn" type="button" data-paint="${p.id}" aria-pressed="false" title="${p.name}">` +
            `<i style="--sw:${p.hex ?? 'transparent'}"${p.hex ? '' : ' class="stock"'} aria-hidden="true"></i><span>${p.name}</span></button>`,
        ).join('')}</div>`;
      paintPane.querySelectorAll<HTMLButtonElement>('.paint-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const id = btn.dataset.paint;
          if (id) choosePaint(id);
        });
      });
    }
    const rimPane = el.garagePanes.querySelector<HTMLElement>('[data-pane="rims"]');
    if (rimPane && !rimPane.dataset.built) {
      rimPane.dataset.built = '1';
      rimPane.innerHTML =
        `<div class="paint-note"><b>ДИСКИ</b><span>Финиш колёсных дисков в шоуруме и на трассе</span></div>` +
        `<div class="paint-grid" role="group" aria-label="Диски">${RIMS.map(
          (r) =>
            `<button class="paint-btn rim-btn" type="button" data-rim="${r.id}" aria-pressed="false" title="${r.name}">` +
            `<i style="--sw:${r.hex ?? 'transparent'}"${r.hex ? '' : ' class="stock"'} aria-hidden="true"></i><span>${r.name}</span></button>`,
        ).join('')}</div>`;
      rimPane.querySelectorAll<HTMLButtonElement>('.rim-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const id = btn.dataset.rim;
          if (id) chooseRim(id);
        });
      });
    }
    const neonPane = el.garagePanes.querySelector<HTMLElement>('[data-pane="neon"]');
    if (neonPane && !neonPane.dataset.built) {
      neonPane.dataset.built = '1';
      const neons = SHOP.filter((x) => x.kind === 'neon');
      neonPane.innerHTML =
        `<div class="paint-note"><b>НЕОН-ПОДСВЕТКА</b><span>Цветное свечение под днищем в шоуруме и на трассе</span></div>` +
        `<div class="paint-grid" role="group" aria-label="Неон">` +
        `<button class="paint-btn neon-btn" type="button" data-neon="neon:none" aria-pressed="false" title="Выкл"><i class="stock" aria-hidden="true"></i><span>ВЫКЛ</span></button>` +
        neons
          .map(
            (n) =>
              `<button class="paint-btn neon-btn" type="button" data-neon="${n.id}" aria-pressed="false" title="${n.name}">` +
              `<i style="--sw:${n.hex}; box-shadow:0 0 10px -2px ${n.hex}" aria-hidden="true"></i><span>${n.name.replace('НЕОН ', '')}</span></button>`,
          )
          .join('') +
        `</div><p class="neon-note">Неон — только косметика. Открывается в ШОПЕ за монеты или Telegram Stars.</p>`;
      neonPane.querySelectorAll<HTMLButtonElement>('.neon-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const id = btn.dataset.neon;
          if (id) chooseNeon(id);
        });
      });
    }
    for (const c of COSMETIC_PANES) {
      const pane = el.garagePanes.querySelector<HTMLElement>(`[data-pane="${c.tab}"]`);
      if (!pane || pane.dataset.built) continue;
      pane.dataset.built = '1';
      const sw = (c.swatches ?? []).map((col) => `<i style="--sw:${col}"></i>`).join('');
      pane.innerHTML =
        `<div class="cosmetic-card"><b>${c.title}</b><p>${c.note}</p>` +
        `<div class="swatches" aria-hidden="true">${sw}</div><span class="soon-badge">СКОРО</span></div>`;
    }
  }
  const tabs = [...(el.garageTabs?.querySelectorAll<HTMLButtonElement>('.garage-tab') ?? [])];
  if (el.garageTabs && el.garageTabs.dataset.bound !== '1') {
    el.garageTabs.dataset.bound = '1';
    for (const btn of tabs) {
      btn.addEventListener('click', () => {
        const tab = btn.dataset.tab as GarageTab | undefined;
        if (!tab || tab === activeTab) return;
        uiCue('click');
        activeTab = tab;
        renderTab();
      });
    }
    el.garageTabs.addEventListener('keydown', (e) => {
      const idx = tabs.indexOf(document.activeElement as HTMLButtonElement);
      if (idx < 0) return;
      let next = -1;
      if (e.key === 'ArrowRight') next = (idx + 1) % tabs.length;
      else if (e.key === 'ArrowLeft') next = (idx - 1 + tabs.length) % tabs.length;
      else if (e.key === 'Home') next = 0;
      else if (e.key === 'End') next = tabs.length - 1;
      if (next < 0) return;
      e.preventDefault();
      tabs[next].focus();
      tabs[next].click();
    });
  }
  renderTab();
  renderPaints();
  renderRims();
  renderNeon();
}

function renderTab() {
  el.garageTabs?.querySelectorAll<HTMLButtonElement>('.garage-tab').forEach((btn) => {
    const on = btn.dataset.tab === activeTab;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-selected', String(on));
    btn.tabIndex = on ? 0 : -1;
  });
  el.garagePanes?.querySelectorAll<HTMLElement>('.garage-pane').forEach((pane) => {
    pane.classList.toggle('hidden', pane.dataset.pane !== activeTab);
  });
}

function renderUpgrades(car: CarInfo) {
  if (!el.garagePanes) return;
  const levels = levelsOf(readBook(), car.key);
  const coins = readCoins();
  el.garagePanes.querySelectorAll<HTMLElement>('.upg-row').forEach((row) => {
    const axis = row.dataset.axis as UpgradeKey;
    const lv = levelOf(levels, axis);
    const lvEl = row.querySelector<HTMLElement>('.upg-lv');
    if (lvEl) lvEl.textContent = `УР. ${lv}/${MAX_LEVEL}`;
    row.querySelectorAll<HTMLElement>('.upg-pips i').forEach((pip, i) => pip.classList.toggle('on', i < lv));
    const btn = row.querySelector<HTMLButtonElement>('.upg-btn');
    if (!btn) return;
    const cost = upgradeCost(axis, lv);
    if (cost === null) {
      btn.textContent = 'МАКС.';
      btn.disabled = true;
      btn.dataset.state = 'max';
    } else {
      const poor = coins < cost;
      btn.innerHTML = `УЛУЧШИТЬ <b>${fmtCoins(cost)}</b>`;
      btn.disabled = poor;
      btn.dataset.state = poor ? 'poor' : 'ok';
      btn.title = poor ? `Нужно ${fmtCoins(cost)} монет` : `Улучшить: ${UPGRADE_LABELS[axis]}`;
    }
  });
}

function renderPaints() {
  const pane = el.garagePanes?.querySelector<HTMLElement>('[data-pane="paint"]');
  if (!pane) return;
  const cur = paintOf(previewKey);
  pane.querySelectorAll<HTMLButtonElement>('.paint-btn').forEach((btn) => {
    const id = btn.dataset.paint ?? '';
    const def = PAINTS.find((p) => p.id === id);
    const locked = !!def?.premium && !ownsItem('paint:' + id);
    btn.classList.toggle('locked', locked);
    const on = id === cur;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-pressed', String(on));
    btn.title = locked ? `${def?.name ?? id} — открой в ШОПЕ` : def?.name ?? id;
  });
}

function renderNeon() {
  const pane = el.garagePanes?.querySelector<HTMLElement>('[data-pane="neon"]');
  if (!pane) return;
  const cur = neonOf(previewKey);
  pane.querySelectorAll<HTMLButtonElement>('.neon-btn').forEach((btn) => {
    const id = btn.dataset.neon ?? '';
    const locked = id !== 'neon:none' && !ownsItem(id);
    btn.classList.toggle('locked', locked);
    const on = id === cur;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-pressed', String(on));
  });
}

function renderRims() {
  const pane = el.garagePanes?.querySelector<HTMLElement>('[data-pane="rims"]');
  if (!pane) return;
  const cur = rimOf(previewKey);
  pane.querySelectorAll<HTMLButtonElement>('.rim-btn').forEach((btn) => {
    const on = btn.dataset.rim === cur;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-pressed', String(on));
  });
}

export function tryUpgrade(axis: UpgradeKey): boolean {
  const car = carByKey.get(previewKey);
  if (!car) return false;
  const before = upgradeCost(axis, levelOf(levelsOf(readBook(), car.key), axis));
  if (before === null || !buyUpgrade(car.key, axis)) {
    uiCue('deny');
    return false;
  }
  uiCue('confirm');
  updateGarage();
  renderSelectedCar();
  applySelectedTuning();
  return true;
}

async function loadCarAsset(car: CarInfo): Promise<void> {
  if (carLoaded.has(car.key)) return;
  let job = carJobs.get(car.key);
  if (!job) {
    carLoading.add(car.key);
    updateGarage();
    job = (async () => {
      const root = new URL('./assets/cars/', document.baseURI).href;
      const ver = '?v=6';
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
      let detailBytes: Uint8Array<ArrayBuffer> = new Uint8Array(0);
      let dw = 0;
      let dh = 0;
      if (dblob) {
        const det = await decode(dblob, true);
        detailBytes = new Uint8Array(det.data);
        dw = det.width;
        dh = det.height;
      }
      wasmLoadCar(car.key, new Uint8Array(vcar), rgba, base.width, base.height, detailBytes, dw, dh);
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

function lineupOthers(): CarInfo[] {
  if (!manifest) return [];
  const others: CarInfo[] = [];
  const kb = manifest.bases.find((b) => b.id === 'kestrel');
  if (kb && !kb.cars.some((c) => c.key === selectedKey)) others.push(kb.cars[0]);
  const selBase = baseByKey.get(selectedKey)?.id;
  for (const b of manifest.bases) {
    if (b.id === 'kestrel' || b.id === selBase) continue;
    others.push(b.cars[0]);
  }
  return others.slice(0, 3);
}

function applyLineup() {
  if (!manifest || !carLoaded.has(selectedKey)) return;
  const others = lineupOthers();
  if (others.length < 3) return;
  wasmSetLineup(selectedKey, others[0].key, others[1].key, others[2].key);
}

/** Loads race rivals with real models right after the menu becomes interactive. */
function prefetchLineup() {
  const token = ++lineupCancel;
  const list = lineupOthers();
  let i = 0;
  const step = () => {
    if (token !== lineupCancel || i >= list.length) return;
    const car = list[i++];
    loadCarAsset(car)
      .catch(() => {})
      .finally(() => {
        if (token === lineupCancel) window.setTimeout(step, 30);
      });
  };
  window.setTimeout(step, 0);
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
    btn.setAttribute('role', 'option');
    btn.setAttribute('aria-selected', 'false');
    const tag = document.createElement('span');
    tag.className = 'model-badge';
    tag.textContent = car.class;
    const nm = document.createElement('span');
    nm.className = 'model-name';
    nm.textContent = car.name;
    const price = document.createElement('span');
    price.className = 'model-price';
    btn.append(tag, nm, price);
    btn.addEventListener('click', () => pickModel(car.key));
    el.garageModels.append(btn);
    modelBtnByKey.set(car.key, btn);
  }
}

type ActionKind = 'owned' | 'selected' | 'buy' | 'poor' | 'locked';

function actionState(car: CarInfo): { label: string; disabled: boolean; kind: ActionKind } {
  if (owned.has(car.key)) {
    if (car.key === selectedKey) return { label: 'ВЫБРАНО', disabled: true, kind: 'selected' };
    return { label: 'ВЫБРАТЬ', disabled: false, kind: 'owned' };
  }
  const baseId = baseByKey.get(car.key)?.id ?? '';
  if (!baseUnlocked(baseId)) return { label: `НУЖНО ${baseNeed(baseId)} ★`, disabled: true, kind: 'locked' };
  const coins = readCoins();
  const price = carPrice(car);
  if (coins < price) return { label: `НЕ ХВАТАЕТ ${fmtCoins(price - coins)}`, disabled: true, kind: 'poor' };
  return { label: `КУПИТЬ ЗА ${fmtCoins(price)}`, disabled: false, kind: 'buy' };
}

function updateGarage() {
  if (!manifest) return;
  const base = manifest.bases.find((b) => b.id === activeBaseId) ?? manifest.bases[0];
  const stars = driverStars();
  const baseOn = stars >= baseNeed(base.id);
  for (const b of manifest.bases) {
    const chip = chipByBase.get(b.id);
    if (!chip) continue;
    const on = b.id === base.id;
    chip.classList.toggle('on', on);
    chip.classList.toggle('locked', stars < baseNeed(b.id));
    chip.setAttribute('aria-selected', String(on));
  }
  el.garage.style.setProperty('--accent', base.accent);
  el.garage.classList.toggle('base-locked', !baseOn);
  const total = carByKey.size;
  const ownedCount = [...owned].filter((k) => carByKey.has(k)).length;
  if (el.garageKicker) setText(el.garageKicker, `ГАРАЖ · ${ownedCount} ИЗ ${total} МАШИН`);
  if (el.garageTitle) setText(el.garageTitle, base.name);
  if (modelsBaseId !== base.id) renderModels();
  for (const [key, btn] of modelBtnByKey) {
    const car = carByKey.get(key);
    if (!car) continue;
    const on = key === previewKey;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-selected', String(on));
    const has = owned.has(key);
    btn.classList.toggle('owned', has);
    btn.classList.toggle('locked', !baseOn && !has);
    btn.classList.toggle('busy', carLoading.has(key) && !carLoaded.has(key));
    const tag = btn.querySelector<HTMLElement>('.model-badge');
    if (tag) tag.textContent = carLoading.has(key) && !carLoaded.has(key) ? '…' : car.class;
    const price = btn.querySelector<HTMLElement>('.model-price');
    if (price) price.textContent = has ? (key === selectedKey ? 'ВЫБРАНА' : 'В ГАРАЖЕ') : baseOn ? fmtCoins(carPrice(car)) : `★ ${baseNeed(base.id)}`;
  }
  const sel = carByKey.get(previewKey);
  if (sel) {
    setText(el.garageName, sel.name);
    setText(el.garageClass, sel.class);
    const has = owned.has(sel.key);
    setText(el.garagePrice, has ? 'В ГАРАЖЕ' : baseOn ? fmtPrice(carPrice(sel)) : `НУЖНО ${baseNeed(base.id)} ★`);
    el.garagePrice.classList.toggle('free', has || (baseOn && carPrice(sel) <= 0));
    el.garagePrice.classList.toggle('locked', !baseOn && !has);
    if (el.garagePriceLabel) setText(el.garagePriceLabel, !baseOn && !has ? 'ДОСТУП' : 'ЦЕНА');
    setText(el.garageBlurb, sel.blurb);
    const levels = levelsOf(readBook(), sel.key);
    const pr = performanceRating(sel.stats, levels);
    const basePr = performanceRating(sel.stats, {});
    if (el.garagePr) setText(el.garagePr, String(pr));
    if (el.garagePrDelta) setText(el.garagePrDelta, pr > basePr ? `+${pr - basePr} PR` : '');
    const tuned = tunedStats(sel.stats, levels);
    const statSig = `${sel.key}:${UPGRADE_KEYS.map((k) => levelOf(levels, k)).join('')}`;
    if (el.garageStats.dataset.for !== statSig) {
      el.garageStats.dataset.for = statSig;
      el.garageStats.innerHTML = STAT_LABELS.map(([k, label]) => {
        const v = Math.max(1, tuned[k]);
        const segs = Array.from({ length: 5 }, (_, i) => `<i${i < Math.min(5, Math.round(v)) ? ' class="on"' : ''}></i>`).join('');
        return `<span class="stat" role="img" aria-label="${label} ${v.toFixed(1)}"><small>${label}</small><span class="seg">${segs}</span><em>${v.toFixed(1)}</em></span>`;
      }).join('');
    }
    renderUpgrades(sel);
    renderPaints();
    renderRims();
    renderNeon();
    const act = actionState(sel);
    el.garageAction.textContent = act.label;
    el.garageAction.disabled = act.disabled;
    el.garageAction.dataset.kind = act.kind;
    el.garageAction.classList.toggle('is-selected', act.kind === 'selected');
    el.garageAction.classList.toggle('is-owned', act.kind === 'owned');
    el.garageAction.classList.toggle('is-poor', act.kind === 'poor');
    el.garageAction.classList.toggle('is-locked', act.kind === 'locked');
    el.garageAction.setAttribute('aria-disabled', String(act.disabled));
  }
  renderCoins();
  syncShowroom();
}

function cancelBasePrefetch(baseId?: string) {
  for (const k of [...prefetchingBases.keys()]) {
    if (!baseId || k === baseId) prefetchingBases.delete(k);
  }
}

function prefetchBase(baseId: string) {
  if (!manifest || prefetchingBases.has(baseId)) return;
  const base = manifest.bases.find((b) => b.id === baseId);
  if (!base) return;
  prefetchingBases.set(baseId, true);
  void (async () => {
    // only warm models while the garage stays open on this base
    for (const c of base.cars) {
      if (!state.garageOpen || activeBaseId !== baseId || !prefetchingBases.get(baseId)) break;
      if (!carLoaded.has(c.key)) await loadCarAsset(c).catch(() => {});
    }
    prefetchingBases.delete(baseId);
  })();
}

function pickModel(key: number) {
  if (!carByKey.has(key)) return;
  uiCue('click');
  previewKey = key;
  updateGarage();
}

function selectCar(key: number) {
  const car = carByKey.get(key);
  if (!car || !owned.has(key)) return;
  if (selectedKey !== key) uiCue('click');
  selectedKey = key;
  previewKey = key;
  const b = baseByKey.get(key);
  if (b) activeBaseId = b.id;
  saveCar(key);
  applySelectedTuning();
  renderSelectedCar();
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
  if (b && state.garageOpen) prefetchBase(b.id);
}

function buyOrSelect() {
  const car = carByKey.get(previewKey);
  if (!car) return;
  if (owned.has(car.key)) {
    if (car.key !== selectedKey) selectCar(car.key);
    return;
  }
  if (!baseUnlocked(baseByKey.get(car.key)?.id ?? '')) {
    uiCue('deny');
    updateGarage();
    return;
  }
  const price = carPrice(car);
  if (price > 0 && (readCoins() < price || !spendCoins(price))) {
    uiCue('deny');
    updateGarage();
    return;
  }
  owned.add(car.key);
  writeGarage([...owned]);
  uiCue('confirm');
  selectCar(car.key);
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
    const need = baseNeed(b.id);
    chip.title = need > 0 ? `${b.tagline} · нужно ${need} ★` : b.tagline;
    const dot = document.createElement('i');
    dot.setAttribute('aria-hidden', 'true');
    const nm = document.createElement('span');
    nm.textContent = b.name;
    chip.append(dot, nm);
    if (need > 0) {
      const badge = document.createElement('span');
      badge.className = 'base-stars';
      badge.textContent = `★ ${need}`;
      chip.append(badge);
    }
    chip.addEventListener('click', () => {
      if (activeBaseId === b.id) return;
      uiCue('click');
      activeBaseId = b.id;
      const keep = owned.has(selectedKey) && baseByKey.get(selectedKey)?.id === b.id;
      previewKey = keep ? selectedKey : b.cars[0].key;
      updateGarage();
      if (state.garageOpen) prefetchBase(b.id);
      el.garageModels.querySelector<HTMLElement>('.model-btn.on')?.focus();
    });
    el.garageBases.append(chip);
    chipByBase.set(b.id, chip);
  }
  el.garageBases.onkeydown = (e) => {
    const chips = [...el.garageBases.querySelectorAll<HTMLButtonElement>('.base-chip')];
    const idx = chips.indexOf(document.activeElement as HTMLButtonElement);
    if (idx < 0) return;
    let next = -1;
    if (e.key === 'ArrowRight') next = (idx + 1) % chips.length;
    else if (e.key === 'ArrowLeft') next = (idx - 1 + chips.length) % chips.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = chips.length - 1;
    if (next < 0) return;
    e.preventDefault();
    const target = chips[next];
    target.click();
    target.focus();
    target.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  };
  buildUpgradeUi();
}

export function openGarage() {
  if (state.ui !== 'menu' || !manifest || state.mapsOpen) return;
  uiCue('click');
  garageReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : el.btnGarage;
  activeBaseId = baseByKey.get(selectedKey)?.id ?? manifest.bases[0].id;
  previewKey = selectedKey;
  state.garageOpen = true;
  updateGarage();
  el.menu.classList.add('garage-behind');
  show(el.garage);
  syncMenuUi();
  el.btnGarage.setAttribute('aria-expanded', 'true');
  syncBackButton();
  prefetchBase(activeBaseId);
  (el.garageModels.querySelector<HTMLElement>('.model-btn.on') ?? el.garageBases.querySelector<HTMLElement>('.base-chip.on'))?.focus();
}

export function closeGarage(restoreFocus = true) {
  if (!state.garageOpen) return;
  state.garageOpen = false;
  previewKey = selectedKey;
  activeBaseId = baseByKey.get(selectedKey)?.id ?? activeBaseId;
  cancelBasePrefetch();
  if (showroomKey >= 0) {
    wasmSetShowroom(-1);
    showroomKey = -1;
  }
  hide(el.garage);
  el.menu.classList.remove('garage-behind');
  el.btnGarage.setAttribute('aria-expanded', 'false');
  syncBackButton();
  if (restoreFocus) (garageReturnFocus ?? el.btnGarage).focus();
  garageReturnFocus = null;
}

el.btnGarage.addEventListener('click', openGarage);
el.menuCarCard.addEventListener('click', openGarage);
el.garageClose.addEventListener('click', () => {
  uiCue('click');
  closeGarage();
});
el.garageAction.addEventListener('click', buyOrSelect);
el.garage.addEventListener('pointerdown', (e) => {
  if (e.target === el.garage) closeGarage();
});
el.garage.addEventListener('keydown', (e) => {
  if (e.key !== 'Tab') return;
  const focusables = [...el.garage.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled])')];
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

export function initMaps(list: MapInfo[]) {
  maps = list;
  renderMaps();
}

export async function loadCars(): Promise<number> {
  const t0 = performance.now();
  const res = await fetch(new URL('./assets/cars/manifest.json?v=8', document.baseURI));
  if (!res.ok) throw new Error(`manifest HTTP ${res.status}`);
  manifest = (await res.json()) as CarManifest;
  let firstFree = 0;
  for (const b of manifest.bases) {
    for (const c of b.cars) {
      carByKey.set(c.key, c);
      baseByKey.set(c.key, b);
      if (carPrice(c) <= 0) {
        if (!firstFree) firstFree = c.key;
        owned.add(c.key);
      }
    }
  }
  // restore garage; migrate legacy saves (previously selected car counts as owned)
  const stored = readGarage();
  if (stored) for (const k of stored) if (carByKey.has(k)) owned.add(k);
  const saved = readSavedCar();
  if (carByKey.has(saved)) owned.add(saved);
  writeGarage([...owned]);
  selectedKey = carByKey.has(saved) && owned.has(saved) ? saved : firstFree || manifest.bases[0].cars[0].key;
  previewKey = selectedKey;
  activeBaseId = baseByKey.get(selectedKey)?.id ?? manifest.bases[0].id;
  buildGarage();
  applySelectedTuning();
  applyStoredPaints();
  applyStoredRims();
  applyStoredNeon();
  renderSelectedCar();
  renderCoins();
  updateGarage();
  const sel = carByKey.get(selectedKey);
  if (sel) await loadCarAsset(sel).catch((e) => console.warn('car failed:', sel.id, e));
  applyLineup();
  prefetchLineup();
  return performance.now() - t0;
}

export function syncMenuUi() {
  applySelectedTuning();
  renderCoins();
  renderSelectedCar();
  renderBest();
  updateGarage();
}

/** Test hook: selects any car, granting it to the garage first. */
export function testSelectCar(key: number) {
  if (!carByKey.has(key)) return;
  if (!owned.has(key)) {
    owned.add(key);
    writeGarage([...owned]);
  }
  selectCar(key);
}

export { openMaps, closeMaps, selectCar, buyOrSelect };
export { renderNeon, pushNeon };

window.addEventListener('virazh:shop-changed', () => {
  renderPaints();
  renderNeon();
  applyStoredNeon();
  renderSelectedCar();
});
