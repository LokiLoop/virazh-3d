// Cosmetic wheel finishes: per-car selection, persisted in localStorage, pushed into the wasm shader.

import { linearRgb } from './paint';

export type RimDef = { id: string; name: string; hex: string | null };
export type RimBook = Record<string, string>;

export const RIMS: RimDef[] = [
  { id: 'stock', name: 'ЗАВОДСКИЕ', hex: null },
  { id: 'silver', name: 'СЕРЕБРО', hex: '#c9d3e3' },
  { id: 'black', name: 'ЧЁРНЫЙ МАТ', hex: '#1b1e2a' },
  { id: 'gold', name: 'ЗОЛОТО', hex: '#ffb347' },
  { id: 'cyan', name: 'НЕОН-ЦИАН', hex: '#2de2ff' },
  { id: 'crimson', name: 'КАРМИН', hex: '#e0243a' },
  { id: 'violet', name: 'УЛЬТРАФИОЛЕТ', hex: '#7c4dff' },
  { id: 'bronze', name: 'БРОНЗА', hex: '#b56a2a' },
  { id: 'white', name: 'БЕЛЫЙ', hex: '#f2f5ff' },
  { id: 'lime', name: 'ЛАЙМ', hex: '#9dff3c' },
];

const BOOK_KEY = 'virazh3d.rims';
const VALID = new Set(RIMS.map((r) => r.id));

export function readRims(): RimBook {
  try {
    const raw = JSON.parse(localStorage.getItem(BOOK_KEY) || '{}') as unknown;
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {};
    const out: RimBook = {};
    for (const [k, v] of Object.entries(raw as Record<string, unknown>)) {
      if (typeof v === 'string' && VALID.has(v)) out[k] = v;
    }
    return out;
  } catch {
    return {};
  }
}

export function rimOf(key: number): string {
  return readRims()[String(key)] ?? 'stock';
}

export function setRim(key: number, id: string): void {
  const book = readRims();
  if (!VALID.has(id) || id === 'stock') delete book[String(key)];
  else book[String(key)] = id;
  try {
    localStorage.setItem(BOOK_KEY, JSON.stringify(book));
  } catch {
    /* ignore */
  }
}

export function rimRgb(id: string | undefined): [number, number, number] | null {
  const def = RIMS.find((r) => r.id === id);
  return def?.hex ? linearRgb(def.hex) : null;
}
