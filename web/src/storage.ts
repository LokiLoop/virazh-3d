// localStorage persistence: records, coins, selected map/car, audio settings.

export type Best = { time: number; place: number; splits?: number[] };
export type AudioSettings = { music: boolean; sfx: boolean; muted: boolean; music_vol: number; sfx_vol: number };

export const bestKey = (id: number) => (id === 0 ? 'virazh3d.best' : `virazh3d.best.${id}`);

export function readBest(mapId: number): Best | null {
  try {
    const raw = localStorage.getItem(bestKey(mapId));
    if (!raw) return null;
    const b = JSON.parse(raw) as Best;
    return typeof b.time === 'number' && b.time > 0 ? b : null;
  } catch {
    return null;
  }
}

/** World Tour stars for a finishing place: 1st = 3, 2nd = 2, 3rd = 1, 4th = 0. */
export function starsForPlace(place: number): number {
  return place >= 1 && place <= 3 ? 4 - place : 0;
}

export function writeBest(mapId: number, best: Best) {
  try {
    localStorage.setItem(bestKey(mapId), JSON.stringify(best));
  } catch {
    /* ignore */
  }
}

export function readCoins(): number {
  try {
    return Number(localStorage.getItem('virazh3d.coins') || 0) | 0;
  } catch {
    return 0;
  }
}

export function addCoins(n: number) {
  try {
    localStorage.setItem('virazh3d.coins', String(readCoins() + n));
  } catch {
    /* ignore */
  }
}

export function readSavedMap(): number {
  try {
    return Number(localStorage.getItem('virazh3d.map') || 0);
  } catch {
    return 0;
  }
}

export function saveMap(id: number) {
  try {
    localStorage.setItem('virazh3d.map', String(id));
  } catch {
    /* ignore */
  }
}

export function readSavedCar(): number {
  try {
    return Number(localStorage.getItem('virazh3d.car'));
  } catch {
    return NaN;
  }
}

export function saveCar(key: number) {
  try {
    localStorage.setItem('virazh3d.car', String(key));
  } catch {
    /* ignore */
  }
}

export function readTilt(): boolean {
  try {
    return localStorage.getItem('virazh3d.tilt') === '1';
  } catch {
    return false;
  }
}

export function saveTilt(on: boolean) {
  try {
    localStorage.setItem('virazh3d.tilt', on ? '1' : '0');
  } catch {
    /* ignore */
  }
}

export function readAudioSettings(): AudioSettings {
  const out: AudioSettings = { music: true, sfx: true, muted: false, music_vol: 100, sfx_vol: 100 };
  const vol = (v: unknown, fallback: number) =>
    typeof v === 'number' && Number.isFinite(v) ? Math.max(0, Math.min(100, Math.round(v))) : fallback;
  try {
    const raw = localStorage.getItem('virazh3d.audio');
    if (!raw) return out;
    const p = JSON.parse(raw) as Partial<AudioSettings>;
    if (typeof p.music === 'boolean') out.music = p.music;
    if (typeof p.sfx === 'boolean') out.sfx = p.sfx;
    if (typeof p.muted === 'boolean') out.muted = p.muted;
    out.music_vol = vol(p.music_vol, 100);
    out.sfx_vol = vol(p.sfx_vol, 100);
  } catch {
    /* ignore */
  }
  return out;
}

export function saveAudioSettings(s: AudioSettings) {
  try {
    localStorage.setItem('virazh3d.audio', JSON.stringify(s));
  } catch {
    /* ignore */
  }
}

// ---------- garage ----------
export function readGarage(): number[] | null {
  try {
    const raw = localStorage.getItem('virazh3d.garage');
    if (!raw) return null;
    const list = JSON.parse(raw) as unknown;
    return Array.isArray(list) ? list.filter((n): n is number => typeof n === 'number' && Number.isFinite(n)) : null;
  } catch {
    return null;
  }
}

export function writeGarage(keys: number[]) {
  try {
    localStorage.setItem('virazh3d.garage', JSON.stringify([...new Set(keys)].sort((a, b) => a - b)));
  } catch {
    /* ignore */
  }
}

/** Deducts coins if enough are available; returns false when the balance is too low. */
export function spendCoins(n: number): boolean {
  if (n < 0) return false;
  const have = readCoins();
  if (have < n) return false;
  try {
    localStorage.setItem('virazh3d.coins', String(have - n));
  } catch {
    return false;
  }
  return true;
}
