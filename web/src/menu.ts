// Menu systems: track select overlay and garage (bases, cars, model loading).

import {
  wasmLoadCar,
  wasmSelectMap,
  wasmSetLineup,
  type BaseInfo,
  type CarInfo,
  type CarManifest,
  type CarStats,
  type MapInfo,
} from './api';
import { uiCue } from './audio';
import { el, fmtTime, hide, setText, show } from './dom';
import { loadMapShape } from './minimap';
import { state } from './state';
import { readBest, readCoins, readSavedCar, saveCar, saveMap } from './storage';
import { setBackVisible } from './telegram';

let maps: MapInfo[] = [];
let currentMapId = 0;
let mapsReturnFocus: HTMLElement | null = null;

export const getMaps = () => maps;
export const getCurrentMapId = () => currentMapId;

const plural = (n: number, forms: [string, string, string]) => {
  const m10 = n % 10;
  const m100 = n % 100;
  if (m10 === 1 && m100 !== 11) return forms[0];
  if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return forms[1];
  return forms[2];
};
const mapTitle = (m: MapInfo) => `${m.length} М · ${m.ramps.length} ${plural(m.ramps.length, ['ТРАМПЛИН', 'ТРАМПЛИНА', 'ТРАМПЛИНОВ'])}`;
export const mapInfo = (id: number) => maps.find((m) => m.id === id) ?? null;

export function renderBest() {
  const b = readBest(currentMapId);
  if (!b) {
    el.menuBest.classList.add('hidden');
    return;
  }
  el.menuBest.classList.remove('hidden');
  el.menuBest.innerHTML = `<span>РЕКОРД <b>${fmtTime(b.time)}</b></span><span>МЕСТО <b>${b.place}</b></span><span>МОНЕТЫ <b>${readCoins()}</b></span>`;
}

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

export function syncBackButton() {
  setBackVisible(state.mapsOpen || state.ui === 'race' || state.ui === 'paused' || state.ui === 'finish');
}

export function applyMap(id: number, announce = false) {
  const m = mapInfo(id) ?? maps[0];
  if (!m) return;
  currentMapId = m.id;
  saveMap(m.id);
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
  uiCue('click');
  applyMap(id);
  closeMaps();
}

function openMaps() {
  if (state.ui !== 'menu' || !maps.length) return;
  uiCue('click');
  mapsReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : el.btnMaps;
  renderMaps();
  state.mapsOpen = true;
  show(el.maps);
  el.btnMaps.setAttribute('aria-expanded', 'true');
  syncBackButton();
  const target = el.mapsGrid.querySelector<HTMLElement>('.map-card.on') ?? el.mapsGrid.querySelector<HTMLElement>('.map-card');
  target?.focus();
}

function closeMaps(restoreFocus = true) {
  if (!state.mapsOpen) return;
  state.mapsOpen = false;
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

export const selectedCarKey = () => selectedKey;
export const isCarLoaded = (k: number) => carLoaded.has(k);
export const getManifest = () => manifest;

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
  if (selectedKey !== key) uiCue('click');
  selectedKey = key;
  const b = baseByKey.get(key);
  if (b) activeBaseId = b.id;
  saveCar(key);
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

export function initMaps(list: MapInfo[]) {
  maps = list;
}

export async function loadCars(): Promise<number> {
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
  const saved = readSavedCar();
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

export { openMaps, closeMaps, selectCar };
