// Driver progression: World Tour stars unlock car collections and milestone coin rewards.

import { addCoins, readBest, starsForPlace } from './storage';

export const MAP_COUNT = 23;
export const MAX_STARS = MAP_COUNT * 3;
export const STAR_GAIN_BONUS = 150;

/** Stars needed to open a collection in the garage (first collection is free). */
export const BASE_STARS: Record<string, number> = { kestrel: 0, streets: 4, lemans: 12, hyper: 24 };
export const BASE_LABELS: Record<string, string> = {
  kestrel: 'McLaren',
  lemans: 'Легенды Ле-Мана',
  hyper: 'Гиперкары',
  streets: 'Улица и трек',
};

export const STAR_REWARDS: { stars: number; coins: number }[] = [
  { stars: 4, coins: 400 },
  { stars: 12, coins: 800 },
  { stars: 24, coins: 1500 },
  { stars: 36, coins: 2500 },
  { stars: 48, coins: 4000 },
  { stars: 69, coins: 8000 },
];

const REWARDS_KEY = 'virazh3d.starRewards';

export function driverStars(): number {
  let n = 0;
  for (let i = 0; i < MAP_COUNT; i++) {
    const b = readBest(i);
    if (b) n += starsForPlace(b.place);
  }
  return n;
}

export function baseNeed(baseId: string): number {
  return BASE_STARS[baseId] ?? 0;
}

export function baseUnlocked(baseId: string, stars = driverStars()): boolean {
  return stars >= baseNeed(baseId);
}

export function claimedStarTiers(): number[] {
  try {
    const raw = JSON.parse(localStorage.getItem(REWARDS_KEY) || '[]');
    return Array.isArray(raw) ? raw.filter((n): n is number => Number.isFinite(n)) : [];
  } catch {
    return [];
  }
}

export function pendingStarRewards(stars = driverStars()): { stars: number; coins: number }[] {
  const claimed = new Set(claimedStarTiers());
  return STAR_REWARDS.filter((r) => stars >= r.stars && !claimed.has(r.stars));
}

export function nextStarReward(stars = driverStars()): { stars: number; coins: number } | null {
  return STAR_REWARDS.find((r) => stars < r.stars) ?? null;
}

/** Claims every reached star milestone once and pays its coins. */
export function claimStarRewards(stars = driverStars()): { coins: number; tiers: number[] } {
  const pending = pendingStarRewards(stars);
  if (!pending.length) return { coins: 0, tiers: [] };
  const claimed = [...new Set([...claimedStarTiers(), ...pending.map((r) => r.stars)])].sort((a, b) => a - b);
  try {
    localStorage.setItem(REWARDS_KEY, JSON.stringify(claimed));
  } catch {
    /* ignore */
  }
  const coins = pending.reduce((sum, r) => sum + r.coins, 0);
  addCoins(coins);
  return { coins, tiers: pending.map((r) => r.stars) };
}
