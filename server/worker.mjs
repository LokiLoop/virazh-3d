// Companion backend for VELOCITY X: NITRO RUSH.
// Cloudflare Worker (ES module) + Node-testable handler. WebCrypto only, no deps.
// Routes:
//   GET  /api/health            -> { ok, bot, kv, appUrl }
//   GET  /api/config            -> { api, bot, botUsername, adsBlockId, appUrl }
//   POST /api/auth              { initData } -> { token, user }
//   POST /api/runs              auth token + { scope, time, place, mode, seed? } -> { ok, rank, entries }
//   GET  /api/leaderboard       ?scope=... -> { scope, entries } (own row gets me:true when authorized)
//   POST /api/shop/invoice      auth token + { itemId } -> { ok, invoiceLink } (Telegram Stars XTR, cosmetic only)
//   POST /api/telegram/webhook  pre_checkout_query / successful_payment / /start -> WebApp button
//   GET  /api/owned             auth token -> { items }

const enc = new TextEncoder();
const dec = new TextDecoder();
const TG_DEFAULT_BASE = 'https://api.telegram.org';

export const CATALOG = {
  'neon:cyan': { title: 'Неон «Циан»', price: 15 },
  'neon:magenta': { title: 'Неон «Маджента»', price: 15 },
  'neon:gold': { title: 'Неон «Золото»', price: 20 },
  'neon:lime': { title: 'Неон «Лайм»', price: 20 },
  'neon:violet': { title: 'Неон «Ультрафиолет»', price: 25 },
  'paint:aurora': { title: 'Краска «Аврора»', price: 49 },
  'paint:chrome': { title: 'Краска «Хром»', price: 49 },
  'paint:plasma': { title: 'Краска «Плазма»', price: 59 },
};

const CORS = { 'access-control-allow-origin': '*', 'access-control-allow-headers': 'content-type, authorization', 'access-control-allow-methods': 'GET, POST, OPTIONS' };

function b64url(bytes) {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}
function fromB64url(str) {
  const pad = str.replace(/-/g, '+').replace(/_/g, '/') + '==='.slice((str.length + 3) % 4);
  const bin = atob(pad);
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}
function hex(buf) {
  return [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');
}
function safeEqual(a, b) {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}
async function hmac(keyBytes, msg) {
  const key = await crypto.subtle.importKey('raw', keyBytes, { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return new Uint8Array(await crypto.subtle.sign('HMAC', key, typeof msg === 'string' ? enc.encode(msg) : msg));
}

/** Validates Telegram WebApp initData; returns the user or null. */
export async function validateInitData(initData, botToken, opts = {}) {
  if (!initData || !botToken) return null;
  const maxAge = opts.maxAgeSec ?? 86400;
  const nowSec = opts.nowSec ?? Math.floor(Date.now() / 1000);
  const params = new URLSearchParams(initData);
  const receivedHash = params.get('hash');
  if (!receivedHash) return null;
  params.delete('hash');
  const dcs = [...params.entries()]
    .map(([k, v]) => [k, v])
    .sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))
    .map(([k, v]) => `${k}=${v}`)
    .join('\n');
  const secret = await hmac(enc.encode('WebAppData'), botToken);
  const expected = hex(await hmac(secret, dcs));
  if (!safeEqual(expected, receivedHash)) return null;
  const authDate = Number(params.get('auth_date') ?? 0);
  if (!Number.isFinite(authDate) || authDate <= 0) return null;
  if (Math.abs(nowSec - authDate) > maxAge) return null;
  try {
    const user = JSON.parse(params.get('user') ?? 'null');
    if (!user || typeof user.id !== 'number') return null;
    return { id: user.id, name: [user.first_name, user.last_name].filter(Boolean).join(' ') || user.username || 'Игрок' };
  } catch {
    return null;
  }
}

export async function issueToken(user, botToken, ttlSec = 7 * 86400) {
  const payload = b64url(enc.encode(JSON.stringify({ uid: user.id, name: user.name, exp: Math.floor(Date.now() / 1000) + ttlSec })));
  const sig = b64url(await hmac(enc.encode(botToken), payload));
  return `${payload}.${sig}`;
}
export async function verifyToken(token, botToken) {
  if (!token || !botToken) return null;
  const [payload, sig] = token.split('.');
  if (!payload || !sig) return null;
  const expected = b64url(await hmac(enc.encode(botToken), payload));
  if (!safeEqual(expected, sig)) return null;
  try {
    const data = JSON.parse(dec.decode(fromB64url(payload)));
    if (typeof data.exp !== 'number' || data.exp < Math.floor(Date.now() / 1000)) return null;
    return { id: data.uid, name: data.name };
  } catch {
    return null;
  }
}

const memory = new Map();
export function __resetStore() {
  memory.clear();
}
function kv(env) {
  const ns = env?.RUNS;
  if (ns && typeof ns.get === 'function') {
    return {
      get: async (k) => {
        const v = await ns.get(k);
        return v == null ? null : typeof v === 'string' ? JSON.parse(v) : v;
      },
      put: async (k, v, opts) => void (await ns.put(k, JSON.stringify(v), opts)),
    };
  }
  return {
    get: async (k) => (memory.has(k) ? JSON.parse(memory.get(k)) : null),
    put: async (k, v) => void memory.set(k, JSON.stringify(v)),
  };
}

function json(data, status = 200) {
  return new Response(JSON.stringify(data), { status, headers: { 'content-type': 'application/json', ...CORS } });
}
const cleanScope = (s) => String(s ?? '').slice(0, 80).replace(/[^\w:.\-]/g, '');
const cleanName = (s) => String(s ?? 'Игрок').replace(/[\u0000-\u001f\u007f]/g, '').trim().slice(0, 24) || 'Игрок';
const cleanCar = (s) => String(s ?? '').replace(/[\u0000-\u001f\u007f]/g, '').trim().slice(0, 28);
const cleanPr = (v) => {
  const n = Math.round(Number(v) || 0);
  return n > 0 ? Math.min(1200, n) : 0;
};

function publicRow(e, meUid) {
  const row = { n: e.n, t: e.t, ts: e.ts, place: e.place ?? 0 };
  if (e.car) row.car = e.car;
  if (e.pr) row.pr = e.pr;
  if (meUid !== undefined && e.uid === meUid) row.me = true;
  return row;
}

function parseCosmeticPayload(payload) {
  const p = String(payload ?? '');
  if (!p.startsWith('cosmetic:')) return null;
  const rest = p.slice(9);
  const cut = rest.lastIndexOf(':');
  if (cut <= 0) return null;
  const itemId = rest.slice(0, cut);
  const uid = Number(rest.slice(cut + 1));
  if (!CATALOG[itemId] || !Number.isFinite(uid)) return null;
  return { itemId, uid };
}

function withStartParam(appUrl, payload) {
  const base = appUrl || 'https://lokiloop.github.io/virazh-3d/';
  try {
    const u = new URL(base);
    if (payload) u.searchParams.set('startapp', payload);
    return u.toString();
  } catch {
    return base;
  }
}

function tgUrl(env, token, method) {
  const base = String(env?.TELEGRAM_API_BASE || TG_DEFAULT_BASE).replace(/\/+$/, '');
  return `${base}/bot${token}/${method}`;
}

async function tgApi(fetchImpl, env, token, method, payload) {
  if (!token) return null;
  try {
    const res = await fetchImpl(tgUrl(env, token, method), {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(payload ?? {}),
    });
    return await res.json().catch(() => null);
  } catch {
    return null;
  }
}

async function botUsername(env, kvStore, fetchImpl, botToken) {
  if (env.BOT_USERNAME) return String(env.BOT_USERNAME);
  if (!botToken) return '';
  const cached = await kvStore.get('config:bot');
  if (cached?.username) return String(cached.username);
  const me = await tgApi(fetchImpl, env, botToken, 'getMe', {});
  const username = me?.result?.username ?? '';
  if (username) await kvStore.put('config:bot', { username });
  return username;
}

export async function handle(request, env = {}, fetchImpl = fetch) {
  const url = new URL(request.url, 'https://worker.local');
  const path = url.pathname;
  const kvStore = kv(env);
  if (request.method === 'OPTIONS') {
    return new Response(null, { status: 204, headers: CORS });
  }
  const botToken = env.BOT_TOKEN ?? '';
  const authUser = async () => {
    const h = request.headers.get('authorization') ?? '';
    const token = h.startsWith('Bearer ') ? h.slice(7) : '';
    return verifyToken(token, botToken);
  };

  if (path === '/api/health' && request.method === 'GET') {
    return json({ ok: true, bot: !!botToken, kv: !!env?.RUNS, appUrl: env.APP_URL ?? '' });
  }

  if (path === '/api/config' && request.method === 'GET') {
    const username = await botUsername(env, kvStore, fetchImpl, botToken);
    return json({
      api: true,
      bot: !!botToken,
      botUsername: username,
      adsBlockId: String(env.ADSGRAM_BLOCK_ID ?? ''),
      appUrl: String(env.APP_URL ?? ''),
    });
  }

  if (path === '/api/auth' && request.method === 'POST') {
    const body = await request.json().catch(() => ({}));
    const user = await validateInitData(body.initData, botToken);
    if (!user) return json({ error: 'INVALID_INIT_DATA' }, 401);
    return json({ token: await issueToken(user, botToken), user });
  }

  if (path === '/api/runs' && request.method === 'POST') {
    const user = await authUser();
    if (!user) return json({ error: 'UNAUTHORIZED' }, 401);
    const body = await request.json().catch(() => ({}));
    const scope = cleanScope(body.scope);
    const time = Number(body.time);
    if (!scope || !(time > 0) || time > 3600) return json({ error: 'BAD_RUN' }, 400);
    const key = `board:${scope}`;
    const entries = (await kvStore.get(key)) ?? [];
    const prevIdx = entries.findIndex((e) => e.uid === user.id);
    const row = {
      uid: user.id,
      n: cleanName(user.name),
      t: +time.toFixed(2),
      ts: Date.now(),
      place: Math.max(0, Math.min(99, Number(body.place) || 0)),
      mode: String(body.mode ?? '').slice(0, 16).replace(/[^\w-]/g, ''),
      seed: body.seed == null || !Number.isFinite(Number(body.seed)) ? null : Number(body.seed),
      car: cleanCar(body.car),
      pr: cleanPr(body.pr),
    };
    if (prevIdx >= 0) {
      if (entries[prevIdx].t <= row.t) {
        return json({ ok: true, rank: entries.findIndex((e) => e.uid === user.id) + 1, entries: entries.slice(0, 20).map((e) => publicRow(e, user.id)) });
      }
      entries.splice(prevIdx, 1);
    }
    entries.push(row);
    entries.sort((a, b) => a.t - b.t);
    const rank = entries.findIndex((e) => e.uid === user.id) + 1;
    const top = entries.slice(0, 100);
    await kvStore.put(key, top);
    return json({ ok: true, rank, entries: top.slice(0, 20).map((e) => publicRow(e, user.id)) });
  }

  if (path === '/api/leaderboard' && request.method === 'GET') {
    const scope = cleanScope(url.searchParams.get('scope'));
    const user = await authUser();
    const entries = ((await kvStore.get(`board:${scope}`)) ?? []).slice(0, 100).map((e) => publicRow(e, user?.id));
    return json({ scope, entries });
  }

  if (path === '/api/shop/invoice' && request.method === 'POST') {
    const user = await authUser();
    if (!user) return json({ error: 'UNAUTHORIZED' }, 401);
    const body = await request.json().catch(() => ({}));
    const item = CATALOG[body.itemId];
    if (!item) return json({ ok: false, reason: 'UNKNOWN_ITEM' }, 400);
    if (!botToken) return json({ ok: false, reason: 'NO_BOT_TOKEN' }, 503);
    const res = await fetchImpl(tgUrl(env, botToken, 'createInvoiceLink'), {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        title: item.title,
        description: 'Косметика VELOCITY X: Nitro Rush. Не влияет на скорость и физику.',
        payload: `cosmetic:${body.itemId}:${user.id}`,
        currency: 'XTR',
        prices: [{ label: item.title, amount: item.price }],
      }),
    });
    const data = await res.json().catch(() => ({}));
    if (!data.ok) return json({ ok: false, reason: 'TELEGRAM_ERROR' }, 502);
    return json({ ok: true, invoiceLink: data.result });
  }

  if (path === '/api/telegram/webhook' && request.method === 'POST') {
    if (env.WEBHOOK_SECRET) {
      const got = request.headers.get('x-telegram-bot-api-secret-token') ?? '';
      if (!safeEqual(got, String(env.WEBHOOK_SECRET))) return json({ error: 'FORBIDDEN' }, 401);
    }
    const update = await request.json().catch(() => ({}));
    if (update.pre_checkout_query) {
      const q = update.pre_checkout_query;
      const parsed = parseCosmeticPayload(q.invoice_payload);
      const item = parsed ? CATALOG[parsed.itemId] : null;
      const valid = !!item && q.currency === 'XTR' && Number(q.total_amount) === item.price;
      await tgApi(fetchImpl, env, botToken, 'answerPreCheckoutQuery',
        valid ? { pre_checkout_query_id: q.id, ok: true } : { pre_checkout_query_id: q.id, ok: false, error_message: 'Товар недоступен' });
      return json({ ok: true });
    }
    const sp = update.message?.successful_payment;
    if (sp) {
      const parsed = parseCosmeticPayload(sp.invoice_payload);
      if (parsed && (sp.currency === undefined || sp.currency === 'XTR')) {
        const key = `owned:${parsed.uid}`;
        const list = (await kvStore.get(key)) ?? [];
        if (!list.includes(parsed.itemId)) list.push(parsed.itemId);
        await kvStore.put(key, list);
      }
      return json({ ok: true });
    }
    const msg = update.message;
    if (typeof msg?.text === 'string' && /^\/start(@\w+)?(\s|$)/.test(msg.text)) {
      const payload = (msg.text.trim().split(/\s+/)[1] ?? '').slice(0, 128);
      const webAppUrl = withStartParam(env.APP_URL, payload);
      if (msg.chat?.id !== undefined) {
        await tgApi(fetchImpl, env, botToken, 'sendMessage', {
          chat_id: msg.chat.id,
          text: payload ? 'Твой вызов готов. Жми «ИГРАТЬ»!' : 'VELOCITY X: NITRO RUSH — аркадные гонки в Telegram.',
          reply_markup: { inline_keyboard: [[{ text: '🏁 ИГРАТЬ', web_app: { url: webAppUrl } }]] },
        });
      }
      return json({ ok: true });
    }
    return json({ ok: true });
  }

  if (path === '/api/owned' && request.method === 'GET') {
    const user = await authUser();
    if (!user) return json({ error: 'UNAUTHORIZED' }, 401);
    const items = ((await kvStore.get(`owned:${user.id}`)) ?? []).filter((id) => !!CATALOG[id]);
    return json({ items });
  }

  return json({ error: 'NOT_FOUND' }, 404);
}

/** Builds a valid initData string (used by tests and local dev tools). */
export async function signInitData(params, botToken) {
  const p = new URLSearchParams({ ...params, auth_date: String(params.auth_date ?? Math.floor(Date.now() / 1000)) });
  const dcs = [...p.entries()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0)).map(([k, v]) => `${k}=${v}`).join('\n');
  const secret = await hmac(enc.encode('WebAppData'), botToken);
  p.set('hash', hex(await hmac(secret, dcs)));
  return p.toString();
}

export default {
  async fetch(request, env, ctx) {
    return handle(request, env, fetch);
  },
};
