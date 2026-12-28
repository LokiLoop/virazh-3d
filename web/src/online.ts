// Online layer: talks to the companion serverless worker (server/worker.mjs) when VITE_API_URL is set.
// Runtime config (/api/config) supplies bot username and Adsgram block id without rebuilding.
// Without a backend or bot token everything degrades to local storage + Telegram links.

import { tg } from './telegram';
import { confirmStarsPurchase, readJson, writeJson } from './meta';

const env = (import.meta as unknown as { env?: Record<string, string | undefined> }).env ?? {};
export const API_URL = (env.VITE_API_URL ?? '').replace(/\/+$/, '');
export const BOT_USERNAME_ENV = env.VITE_BOT_USERNAME ?? '';
export const ADSGRAM_BLOCK_ID_ENV = env.VITE_ADSGRAM_BLOCK_ID ?? '';
const hasApi = () => API_URL.length > 0;

type AuthRes = { token: string; user: { id: number; name: string } };
type RuntimeConfig = { api?: boolean; bot?: boolean; botUsername?: string; adsBlockId?: string; appUrl?: string };
const TOKEN_KEY = 'virazh3d.auth';

let runtime: RuntimeConfig = {};
let configPromise: Promise<void> | null = null;

export const serverConfigured = () => hasApi();
export const onlineConfigured = () => hasApi() && runtime.bot !== false;
export const botUsername = () => runtime.botUsername || BOT_USERNAME_ENV;
export const adsgramBlockId = () => runtime.adsBlockId || ADSGRAM_BLOCK_ID_ENV;
export const runtimeConfig = () => ({
  apiUrl: API_URL,
  loaded: runtime.api === true,
  bot: runtime.bot !== false,
  botUsername: botUsername(),
  adsBlockId: adsgramBlockId(),
  appUrl: runtime.appUrl ?? '',
});

export const readAuth = () => readJson<AuthRes | null>(TOKEN_KEY, null);
export const readAuthToken = () => readAuth()?.token ?? '';
function clearAuth() {
  try {
    localStorage.removeItem(TOKEN_KEY);
  } catch {
    /* ignore */
  }
}

async function request<T>(path: string, init: RequestInit = {}, timeoutMs = 4500): Promise<{ status: number; data: T | null }> {
  if (!hasApi()) return { status: 0, data: null };
  const ctl = new AbortController();
  const t = setTimeout(() => ctl.abort(), timeoutMs);
  try {
    const token = readAuthToken();
    const res = await fetch(API_URL + path, {
      ...init,
      signal: ctl.signal,
      headers: {
        'content-type': 'application/json',
        ...(token ? { authorization: `Bearer ${token}` } : {}),
        ...(init.headers ?? {}),
      },
    });
    let data: T | null = null;
    try {
      data = (await res.json()) as T;
    } catch {
      /* non-JSON response */
    }
    return { status: res.status, data };
  } catch {
    return { status: 0, data: null };
  } finally {
    clearTimeout(t);
  }
}

async function call<T>(path: string, init: RequestInit = {}, timeoutMs = 4500): Promise<T | null> {
  let r = await request<T>(path, init, timeoutMs);
  if (r.status === 401 && path !== '/api/auth' && readAuthToken()) {
    clearAuth();
    const auth = await onlineAuth();
    if (auth?.token) r = await request<T>(path, init, timeoutMs);
  }
  return r.status >= 200 && r.status < 300 ? r.data : null;
}

export async function refreshOnlineConfig(): Promise<RuntimeConfig | null> {
  if (!hasApi()) return null;
  if (!configPromise) {
    configPromise = (async () => {
      const r = await request<RuntimeConfig>('/api/config', { method: 'GET' }, 4000);
      if (r.status >= 200 && r.status < 300 && r.data) runtime = { ...runtime, ...r.data };
    })().finally(() => {
      configPromise = null;
    });
  }
  await configPromise;
  return runtimeConfig();
}

export async function onlineAuth(): Promise<AuthRes | null> {
  if (!hasApi()) return null;
  const cached = readAuth();
  if (cached?.token) return cached;
  const initData = tg?.initData ?? '';
  if (!initData) return null;
  const r = await request<AuthRes>('/api/auth', { method: 'POST', body: JSON.stringify({ initData }) }, 5000);
  if (r.status >= 200 && r.status < 300 && r.data?.token) {
    writeJson(TOKEN_KEY, r.data);
    return r.data;
  }
  return null;
}

export type RunSubmission = { scope: string; time: number; place: number; mode: string; seed?: number | null; code?: string | null; car?: string; pr?: number };
export type RunAck = { ok: boolean; rank: number; entries?: BoardRow[] };
export async function submitRun(run: RunSubmission): Promise<RunAck | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  return call<RunAck>('/api/runs', { method: 'POST', body: JSON.stringify(run) });
}

export type BoardRow = { n: string; t: number; ts: number; place?: number; me?: boolean; car?: string; pr?: number };
export async function fetchLeaderboard(scope: string): Promise<BoardRow[] | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  const res = await call<{ entries: BoardRow[] }>(`/api/leaderboard?scope=${encodeURIComponent(scope)}`);
  return Array.isArray(res?.entries) ? res.entries : null;
}

export type StarsInvoice = { ok: boolean; invoiceLink?: string; reason?: string };
export async function createStarsInvoice(itemId: string): Promise<StarsInvoice | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  return call<StarsInvoice>('/api/shop/invoice', { method: 'POST', body: JSON.stringify({ itemId }) });
}

export async function fetchOwned(): Promise<string[] | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  const res = await call<{ items: string[] }>('/api/owned');
  return Array.isArray(res?.items) ? res.items : null;
}

/** Grants server-confirmed Stars purchases locally and returns newly added item ids. */
export async function syncOwned(): Promise<string[]> {
  const items = await fetchOwned();
  if (!items) return [];
  const added = items.filter((id) => confirmStarsPurchase(id));
  if (added.length && typeof window !== 'undefined') {
    window.dispatchEvent(new CustomEvent('virazh:owned-changed', { detail: { added } }));
  }
  return added;
}

/** Loads runtime config, authenticates via Telegram initData and syncs Stars purchases. */
export async function onlineBootstrap(): Promise<AuthRes | null> {
  if (!hasApi()) return null;
  await refreshOnlineConfig();
  if (!onlineConfigured()) return null;
  const auth = await onlineAuth();
  if (auth) await syncOwned();
  return auth;
}

export function openInvoiceUrl(url: string, onStatus?: (status: string) => void): boolean {
  const wa = tg as unknown as { openInvoice?: (u: string, cb?: (s: string) => void) => void } | undefined;
  if (wa?.openInvoice) {
    wa.openInvoice(url, (s) => onStatus?.(s));
    return true;
  }
  if (/^https:\/\/t\.me\//.test(url)) {
    window.open(url, '_blank', 'noopener');
    onStatus?.('opened');
    return true;
  }
  return false;
}

export function telegramShareUrl(text: string, url: string): string {
  const bot = botUsername();
  if (bot) {
    let payload = '';
    try {
      payload = new URL(url).searchParams.get('challenge') ?? '';
    } catch {
      /* ignore */
    }
    return `https://t.me/${bot}?startapp=${encodeURIComponent(payload)}`;
  }
  return `https://t.me/share/url?url=${encodeURIComponent(url)}&text=${encodeURIComponent(text)}`;
}
