// Asphalt-style upgrade book: 5 axes per car, 5 levels, coins sink, PR rating.

import type { CarInfo, CarStats } from './api';
import { spendCoins } from './storage';

export type UpgradeKey = 'speed' | 'accel' | 'handling' | 'nitro' | 'brake';
export type UpgradeLevels = Partial<Record<UpgradeKey, number>>;
export type Tuning = { speed: number; accel: number; handling: number; nitro: number; brake: number };
export type UpgradeBook = Record<string, UpgradeLevels>;

export const UPGRADE_KEYS: UpgradeKey[] = ['speed', 'accel', 'handling', 'nitro', 'brake'];
export const MAX_LEVEL = 5;
export const UPGRADE_LABELS: Record<UpgradeKey, string> = {
  speed: 'СКОРОСТЬ',
  accel: 'РАЗГОН',
  handling: 'УПРАВЛЕНИЕ',
  nitro: 'НИТРО',
  brake: 'ТОРМОЗА',
};
const BASE_COST: Record<UpgradeKey, number> = { speed: 700, accel: 600, handling: 600, nitro: 800, brake: 450 };
const PER_LEVEL: Record<UpgradeKey, number> = { speed: 0.04, accel: 0.04, handling: 0.04, nitro: 0.04, brake: 0.045 };
const BOOK_KEY = 'virazh3d.upgrades';

export function readBook(): UpgradeBook {
  try {
    const raw = JSON.parse(localStorage.getItem(BOOK_KEY) || '{}') as unknown;
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {};
    const out: UpgradeBook = {};
    for (const [k, v] of Object.entries(raw as Record<string, unknown>)) {
      if (!v || typeof v !== 'object') continue;
      const lv: UpgradeLevels = {};
      for (const axis of UPGRADE_KEYS) {
        const n = Number((v as Record<string, unknown>)[axis]);
        if (Number.isFinite(n) && n > 0) lv[axis] = Math.max(0, Math.min(MAX_LEVEL, Math.floor(n)));
      }
      if (Object.keys(lv).length) out[k] = lv;
    }
    return out;
  } catch {
    return {};
  }
}

function writeBook(book: UpgradeBook) {
  try {
    localStorage.setItem(BOOK_KEY, JSON.stringify(book));
  } catch {
    /* ignore */
  }
}

export function levelsOf(book: UpgradeBook, key: number): UpgradeLevels {
  return book[String(key)] ?? {};
}

export const levelOf = (levels: UpgradeLevels, axis: UpgradeKey): number => levels[axis] ?? 0;

export function upgradeCost(axis: UpgradeKey, fromLevel: number): number | null {
  if (fromLevel >= MAX_LEVEL) return null;
  return Math.round((BASE_COST[axis] * Math.pow(1.55, fromLevel)) / 10) * 10;
}

export function buyUpgrade(key: number, axis: UpgradeKey): boolean {
  const book = readBook();
  const levels = book[String(key)] ?? {};
  const cost = upgradeCost(axis, levelOf(levels, axis));
  if (cost === null || !spendCoins(cost)) return false;
  levels[axis] = levelOf(levels, axis) + 1;
  book[String(key)] = levels;
  writeBook(book);
  return true;
}

/** Maps the 1..5 catalogue stats and upgrade levels onto the Rust tuning multipliers (0.6..1.6). */
export function tuningFor(stats: CarStats, levels: UpgradeLevels): Tuning {
  const m = (stat: number, axis: UpgradeKey) => {
    const base = axis === 'brake' ? 0.88 + 0.05 * stat : 0.84 + 0.055 * stat;
    return Math.max(0.6, Math.min(1.6, base + PER_LEVEL[axis] * levelOf(levels, axis)));
  };
  return {
    speed: m(stats.speed, 'speed'),
    accel: m(stats.accel, 'accel'),
    handling: m(stats.handling, 'handling'),
    nitro: m(stats.nitro, 'nitro'),
    brake: m(stats.handling, 'brake'),
  };
}

export function tunedCar(car: CarInfo, key: number): Tuning {
  return tuningFor(car.stats, levelsOf(readBook(), key));
}

/** Effective stats for garage bars and PR: base 1..5 plus 0.4 per upgrade level (uncapped so PR keeps rising). */
export function tunedStats(stats: CarStats, levels: UpgradeLevels): CarStats & { brake: number } {
  const eff = (stat: number, axis: UpgradeKey) => Math.max(1, stat + 0.4 * levelOf(levels, axis));
  return {
    speed: eff(stats.speed, 'speed'),
    accel: eff(stats.accel, 'accel'),
    handling: eff(stats.handling, 'handling'),
    nitro: eff(stats.nitro, 'nitro'),
    brake: eff(stats.handling, 'brake'),
  };
}

export function performanceRating(stats: CarStats, levels: UpgradeLevels): number {
  const s = tunedStats(stats, levels);
  return Math.round(100 * (0.34 * s.speed + 0.26 * s.accel + 0.2 * s.handling + 0.15 * s.nitro + 0.05 * s.brake));
}
