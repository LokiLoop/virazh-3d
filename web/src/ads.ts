// Rewarded ads for the Telegram Mini App via Adsgram SDK (loaded on demand).
// Block id comes from server /api/config (ADSGRAM_BLOCK_ID) or VITE_ADSGRAM_BLOCK_ID.

import { dayKey, readJson, trackMetric, writeJson } from './meta';
import { addCoins } from './storage';
import { adsgramBlockId } from './online';

export const AD_REWARD_COINS = 120;
export const AD_DAILY_LIMIT = 5;
export const AD_COOLDOWN_MS = 30_000;
const ADS_KEY = 'virazh3d.ads.';
const ADSGRAM_SDK_URL = 'https://sad.adsgram.ai/js/sad.min.js';
const env = (import.meta as unknown as { env?: Record<string, string | undefined> }).env ?? {};
const ADSGRAM_DEBUG = env.VITE_ADSGRAM_DEBUG === '1';

export type AdOutcome = 'reward' | 'skipped' | 'unavailable' | 'limit' | 'cooldown' | 'busy';
type AdsRaw = { watched: number; lastAt: number };
type AdsgramShowResult = { done?: boolean; error?: boolean; state?: string; description?: string };
type AdsgramController = { show(): Promise<AdsgramShowResult>; destroy?(): void };
type AdsgramGlobal = { init(opts: { blockId: string; debug?: boolean }): AdsgramController };
type AdsWindow = Window & { Adsgram?: AdsgramGlobal };

export type AdsState = { watched: number; left: number; limit: number; reward: number; cooldownMs: number };
const todayKey = () => ADS_KEY + dayKey();
const readRaw = (): AdsRaw => {
  const raw = readJson<Partial<AdsRaw>>(todayKey(), {});
  return { watched: Math.max(0, Math.floor(Number(raw.watched) || 0)), lastAt: Number(raw.lastAt) || 0 };
};

export const adsAvailable = () => !!adsgramBlockId();

export function readAdsState(): AdsState {
  const raw = readRaw();
  return {
    watched: raw.watched,
    left: Math.max(0, AD_DAILY_LIMIT - raw.watched),
    limit: AD_DAILY_LIMIT,
    reward: AD_REWARD_COINS,
    cooldownMs: raw.lastAt > 0 ? Math.max(0, AD_COOLDOWN_MS - (Date.now() - raw.lastAt)) : 0,
  };
}

let loading: Promise<AdsgramGlobal | null> | null = null;
function existingSdk(): AdsgramGlobal | null {
  const sdk = (window as AdsWindow).Adsgram;
  return sdk && typeof sdk.init === 'function' ? sdk : null;
}

function loadAdsgram(): Promise<AdsgramGlobal | null> {
  const cur = existingSdk();
  if (cur) return Promise.resolve(cur);
  if (loading) return loading;
  loading = new Promise<AdsgramGlobal | null>((resolve) => {
    let done = false;
    let timer = 0;
    const finish = (sdk: AdsgramGlobal | null) => {
      if (done) return;
      done = true;
      window.clearTimeout(timer);
      resolve(sdk && typeof sdk.init === 'function' ? sdk : null);
    };
    timer = window.setTimeout(() => finish(existingSdk()), 8000);
    const script = document.createElement('script');
    script.src = ADSGRAM_SDK_URL;
    script.async = true;
    script.dataset.adsgram = '1';
    script.onload = () => finish(existingSdk());
    script.onerror = () => finish(null);
    document.head.append(script);
  }).finally(() => {
    loading = null;
  });
  return loading;
}

let controller: AdsgramController | null = null;
let controllerBlock = '';
function controllerFor(sdk: AdsgramGlobal, blockId: string): AdsgramController {
  if (!controller || controllerBlock !== blockId) {
    controller = sdk.init({ blockId, debug: ADSGRAM_DEBUG });
    controllerBlock = blockId;
  }
  return controller;
}

let pending = false;

/** Shows a rewarded ad; grants coins only when the ad is watched to the end. */
export async function watchRewardedAd(): Promise<AdOutcome> {
  if (!adsgramBlockId()) return 'unavailable';
  const st = readAdsState();
  if (st.left <= 0) return 'limit';
  if (st.cooldownMs > 0) return 'cooldown';
  if (pending) return 'busy';
  pending = true;
  try {
    const sdk = await loadAdsgram();
    if (!sdk) return 'unavailable';
    let res: AdsgramShowResult | undefined;
    try {
      res = await controllerFor(sdk, adsgramBlockId()).show();
    } catch (e) {
      res = (e ?? {}) as AdsgramShowResult;
    }
    if (!res || res.error || res.done === false) return res?.error ? 'unavailable' : 'skipped';
    const raw = readRaw();
    writeJson(todayKey(), { watched: raw.watched + 1, lastAt: Date.now() });
    addCoins(AD_REWARD_COINS);
    trackMetric('ads_rewarded');
    window.dispatchEvent(new CustomEvent('virazh:ads-reward', { detail: { coins: AD_REWARD_COINS } }));
    return 'reward';
  } finally {
    pending = false;
  }
}

export function adOutcomeMessage(outcome: AdOutcome): string {
  switch (outcome) {
    case 'reward':
      return `+${AD_REWARD_COINS} монет за просмотр!`;
    case 'skipped':
      return 'Реклама прервана — награда не начислена.';
    case 'limit':
      return `Лимит на сегодня: ${AD_DAILY_LIMIT} из ${AD_DAILY_LIMIT}. Возвращайся завтра!`;
    case 'cooldown': {
      const sec = Math.ceil(readAdsState().cooldownMs / 1000);
      return `Следующая реклама через ${sec} с.`;
    }
    case 'busy':
      return 'Реклама уже загружается…';
    default:
      return 'Реклама сейчас недоступна. Попробуй позже.';
  }
}
