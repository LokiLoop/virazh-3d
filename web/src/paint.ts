// Cosmetic body paints: per-car selection, persisted in localStorage, pushed into the wasm shader.

export type PaintDef = { id: string; name: string; hex: string | null; premium?: boolean };
export type PaintBook = Record<string, string>;

export const PAINTS: PaintDef[] = [
  { id: 'stock', name: 'ЗАВОДСКОЙ', hex: null },
  { id: 'magenta', name: 'МАДЖЕНТА', hex: '#ff2d95' },
  { id: 'orange', name: 'ЗАКАТ', hex: '#ff7a1a' },
  { id: 'cyan', name: 'ЭЛЕКТРИК', hex: '#2de2ff' },
  { id: 'gold', name: 'ЗОЛОТО', hex: '#ffd44d' },
  { id: 'violet', name: 'УЛЬТРАФИОЛЕТ', hex: '#7c4dff' },
  { id: 'pearl', name: 'ЖЕМЧУГ', hex: '#e8edf7' },
  { id: 'crimson', name: 'КАРМИН', hex: '#e0243a' },
  { id: 'lime', name: 'ЛАЙМ', hex: '#9dff3c' },
  { id: 'midnight', name: 'ПОЛНОЧЬ', hex: '#141a2e' },
  { id: 'aurora', name: 'АВРОРА', hex: '#59ffb4', premium: true },
  { id: 'chrome', name: 'ХРОМ', hex: '#dfe7f5', premium: true },
  { id: 'plasma', name: 'ПЛАЗМА', hex: '#ff4fd8', premium: true },
];

const BOOK_KEY = 'virazh3d.paints';
const VALID = new Set(PAINTS.map((p) => p.id));

export function readPaints(): PaintBook {
  try {
    const raw = JSON.parse(localStorage.getItem(BOOK_KEY) || '{}') as unknown;
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {};
    const out: PaintBook = {};
    for (const [k, v] of Object.entries(raw as Record<string, unknown>)) {
      if (typeof v === 'string' && VALID.has(v)) out[k] = v;
    }
    return out;
  } catch {
    return {};
  }
}

export function paintOf(key: number): string {
  return readPaints()[String(key)] ?? 'stock';
}

export function setPaint(key: number, id: string): void {
  const book = readPaints();
  if (!VALID.has(id) || id === 'stock') delete book[String(key)];
  else book[String(key)] = id;
  try {
    localStorage.setItem(BOOK_KEY, JSON.stringify(book));
  } catch {
    /* ignore */
  }
}

/** sRGB hex -> linear rgb [0..1] (the shader works in linear space). */
export function linearRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  const ch = (v: number) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  };
  return [ch((n >> 16) & 255), ch((n >> 8) & 255), ch(n & 255)];
}

export function paintRgb(id: string | undefined): [number, number, number] | null {
  const def = PAINTS.find((p) => p.id === id);
  if (!def?.hex) return null;
  return linearRgb(def.hex);
}
