// Run with: node --test server/worker.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { handle, validateInitData, signInitData, CATALOG, __resetStore } from './worker.mjs';

const BOT = '123456:TEST_TOKEN';

function makeEnv(extra = {}) {
  __resetStore();
  const store = new Map();
  const calls = [];
  const fakeFetch = async (url, init) => {
    calls.push({ url: String(url), body: init?.body ? JSON.parse(init.body) : null });
    if (String(url).includes('createInvoiceLink')) {
      return new Response(JSON.stringify({ ok: true, result: 'https://t.me/$test-invoice' }), { status: 200 });
    }
    return new Response(JSON.stringify({ ok: true, result: true }), { status: 200 });
  };
  return { env: { BOT_TOKEN: BOT, ...extra }, calls, fakeFetch, store };
}

const req = (path, method, body, headers = {}) =>
  new Request('https://worker.local' + path, {
    method,
    headers: { 'content-type': 'application/json', ...headers },
    body: body ? JSON.stringify(body) : undefined,
  });

test('initData validation accepts signed payload and rejects tampering', async () => {
  const initData = await signInitData({ user: JSON.stringify({ id: 42, first_name: 'Иван', username: 'ivan' }) }, BOT);
  const user = await validateInitData(initData, BOT);
  assert.deepEqual(user, { id: 42, name: 'Иван' });
  const tampered = initData.replace('42', '43');
  assert.equal(await validateInitData(tampered, BOT), null);
  assert.equal(await validateInitData(initData, 'other:TOKEN'), null);
  const expired = await signInitData(
    { user: JSON.stringify({ id: 7, first_name: 'Old' }), auth_date: String(Math.floor(Date.now() / 1000) - 200000) },
    BOT,
  );
  assert.equal(await validateInitData(expired, BOT), null);
});

test('auth -> run submission -> leaderboard flow keeps best per user', async () => {
  const { env, fakeFetch } = makeEnv();
  const initData = await signInitData({ user: JSON.stringify({ id: 42, first_name: 'Иван' }) }, BOT);
  const authRes = await handle(req('/api/auth', 'POST', { initData }), env, fakeFetch);
  assert.equal(authRes.status, 200);
  const { token, user } = await authRes.json();
  assert.equal(user.id, 42);
  assert.ok(token.includes('.'));

  assert.equal((await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 44.2 }), env, fakeFetch)).status, 401);

  const hdr = { authorization: `Bearer ${token}` };
  const r1 = await (await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 50.1, place: 2, mode: 'daily' }, hdr), env, fakeFetch)).json();
  assert.equal(r1.ok, true);
  assert.equal(r1.rank, 1);
  const r2 = await (await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 44.2, place: 1, mode: 'daily' }, hdr), env, fakeFetch)).json();
  assert.equal(r2.rank, 1);
  assert.equal(r2.entries.length, 1);
  assert.equal(r2.entries[0].t, 44.2);
  const r3 = await (await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 47.0, place: 1, mode: 'daily' }, hdr), env, fakeFetch)).json();
  assert.equal(r3.entries[0].t, 44.2, 'worse run must not replace best');

  const lb = await (await handle(req('/api/leaderboard?scope=daily%3A2026-12-28', 'GET'), env, fakeFetch)).json();
  assert.equal(lb.entries.length, 1);
  assert.equal(lb.entries[0].t, 44.2);
  assert.equal((await handle(req('/api/runs', 'POST', { scope: 'x', time: -5 }), env, fakeFetch)).status, 401);
});

test('stars invoice is cosmetic-only and requires auth + bot token', async () => {
  const { env, fakeFetch, calls } = makeEnv();
  const initData = await signInitData({ user: JSON.stringify({ id: 9, first_name: 'Ann' }) }, BOT);
  const { token } = await (await handle(req('/api/auth', 'POST', { initData }), env, fakeFetch)).json();
  const hdr = { authorization: `Bearer ${token}` };
  const bad = await handle(req('/api/shop/invoice', 'POST', { itemId: 'car:supra' }, hdr), env, fakeFetch);
  assert.equal(bad.status, 400);
  assert.equal(CATALOG['car:supra'], undefined);
  const ok = await (await handle(req('/api/shop/invoice', 'POST', { itemId: 'neon:cyan' }, hdr), env, fakeFetch)).json();
  assert.equal(ok.ok, true);
  assert.equal(ok.invoiceLink, 'https://t.me/$test-invoice');
  assert.equal(calls[0].body.currency, 'XTR');
  assert.equal(calls[0].body.prices[0].amount, CATALOG['neon:cyan'].price);
  assert.match(calls[0].body.payload, /^cosmetic:neon:cyan:9$/);
  const unauth = await handle(req('/api/shop/invoice', 'POST', { itemId: 'neon:cyan' }), env, fakeFetch);
  assert.equal(unauth.status, 401);
});

test('telegram webhook answers pre_checkout and stores paid cosmetic', async () => {
  const { env, fakeFetch, calls } = makeEnv();
  const pre = await (await handle(req('/api/telegram/webhook', 'POST', { pre_checkout_query: { id: 'q1' } }), env, fakeFetch)).json();
  assert.equal(pre.ok, true);
  assert.equal(calls[0].url.endsWith('/answerPreCheckoutQuery'), true);
  assert.equal(calls[0].body.ok, true);
  await handle(req('/api/telegram/webhook', 'POST', { message: { successful_payment: { invoice_payload: 'cosmetic:paint:aurora:9' } } }), env, fakeFetch);
  const initData = await signInitData({ user: JSON.stringify({ id: 9, first_name: 'Ann' }) }, BOT);
  const { token } = await (await handle(req('/api/auth', 'POST', { initData }), env, fakeFetch)).json();
  const owned = await (await handle(req('/api/owned', 'GET', undefined, { authorization: `Bearer ${token}` }), env, fakeFetch)).json();
  assert.deepEqual(owned.items, ['paint:aurora']);
});

test('unknown routes return 404', async () => {
  const { env, fakeFetch } = makeEnv();
  const res = await handle(req('/api/nope', 'GET'), env, fakeFetch);
  assert.equal(res.status, 404);
});
