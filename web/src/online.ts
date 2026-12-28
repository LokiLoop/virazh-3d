// Optional online layer: talks to the companion worker (server/worker.mjs) when VITE_API_URL is set.
// Without a backend everything degrades to local storage + Telegram links.

import { tg } from './telegram';
import { readJson, writeJson } from './meta';

const env = (import.meta as unknown as { env?: Record<string, string | undefined> }).env ?? {};
export const API_URL = (env.VITE_API_URL ?? '').replace(/\/+$/, '');
export const BOT_USERNAME = env.VITE_BOT_USERNAME ?? '';
export const onlineConfigured = () => API_URL.length > 0;

type AuthRes = { token: string; user: { id: number; name: string } };
const TOKEN_KEY = 'virazh3d.auth';

export const readAuth = () => readJson<AuthRes | null>(TOKEN_KEY, null);
export const readAuthToken = () => readAuth()?.token ?? '';

async function call<T>(path: string, init: RequestInit = {}, timeoutMs = 4500): Promise<T | null> {
  if (!API_URL) return null;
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
    if (!res.ok) return null;
    return (await res.json()) as T;
  } catch {
    return null;
  } finally {
    clearTimeout(t);
  }
}

export async function onlineAuth(): Promise<AuthRes | null> {
  if (!onlineConfigured()) return null;
  const cached = readAuth();
  if (cached?.token) return cached;
  const initData = tg?.initData ?? '';
  if (!initData) return null;
  const res = await call<AuthRes>('/api/auth', { method: 'POST', body: JSON.stringify({ initData }) });
  if (res?.token) writeJson(TOKEN_KEY, res);
  return res;
}

export type RunSubmission = { scope: string; time: number; place: number; mode: string; seed?: number | null; code?: string | null };
export type RunAck = { ok: boolean; rank: number; entries?: BoardRow[] };
export async function submitRun(run: RunSubmission): Promise<RunAck | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  return call<RunAck>('/api/runs', { method: 'POST', body: JSON.stringify(run) });
}

export type BoardRow = { n: string; t: number; ts: number; me?: boolean };
export async function fetchLeaderboard(scope: string): Promise<BoardRow[] | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  const res = await call<{ entries: BoardRow[] }>(`/api/leaderboard?scope=${encodeURIComponent(scope)}`);
  return res?.entries ?? null;
}

export type StarsInvoice = { ok: boolean; invoiceLink?: string; reason?: string };
export async function createStarsInvoice(itemId: string): Promise<StarsInvoice | null> {
  if (!onlineConfigured()) return null;
  if (!readAuthToken()) await onlineAuth();
  return call<StarsInvoice>('/api/shop/invoice', { method: 'POST', body: JSON.stringify({ itemId }) });
}

export function openInvoiceUrl(url: string): boolean {
  const wa = tg as unknown as { openInvoice?: (u: string, cb?: (s: string) => void) => void } | undefined;
  if (wa?.openInvoice) {
    wa.openInvoice(url, () => {});
    return true;
  }
  if (/^https:\/\/t\.me\//.test(url)) {
    window.open(url, '_blank', 'noopener');
    return true;
  }
  return false;
}

export function telegramShareUrl(text: string, url: string): string {
  const base = BOT_USERNAME ? `https://t.me/${BOT_USERNAME}` : 'https://t.me/share/url';
  if (BOT_USERNAME) return `${base}?startapp=${encodeURIComponent(url.split('challenge=')[1] ?? '')}`;
  return `${base}?url=${encodeURIComponent(url)}&text=${encodeURIComponent(text)}`;
}
