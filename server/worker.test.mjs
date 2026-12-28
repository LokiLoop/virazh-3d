// Run with: node --test server/worker.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { handle, validateInitData, signInitData, CATALOG, __resetStore } from './worker.mjs';
import { setupBot } from './setup.mjs';

const BOT = '123456:TEST_TOKEN';

function makeEnv(extra = {}) {
  __resetStore();
  const calls = [];
  const fakeFetch = async (url, init) => {
    const u = String(url);
    const body = init?.body ? JSON.parse(init.body) : null;
    calls.push({ url: u, body });
    if (u.includes('/getMe')) return new Response(JSON.stringify({ ok: true, result: { id: 1, is_bot: true, username: 'virazh_test_bot' } }), { status: 200 });
    if (u.includes('createInvoiceLink')) return new Response(JSON.stringify({ ok: true, result: 'https://t.me/$test-invoice' }), { status: 200 });
    return new Response(JSON.stringify({ ok: true, result: true }), { status: 200 });
  };
  return { env: { BOT_TOKEN: BOT, ...extra }, calls, fakeFetch };
}

const req = (path, method, body, headers = {}) =>
  new Request('https://worker.local' + path, {
    method,
    headers: { 'content-type': 'application/json', ...headers },
    body: body ? JSON.stringify(body) : undefined,
  });

async function authToken(env, fakeFetch, id = 42, first_name = 'Иван') {
  const initData = await signInitData({ user: JSON.stringify({ id, first_name }) }, BOT);
  const res = await handle(req('/api/auth', 'POST', { initData }), env, fakeFetch);
  assert.equal(res.status, 200);
  return (await res.json()).token;
}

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

test('auth -> run submission -> leaderboard flow keeps best per user and marks me', async () => {
  const { env, fakeFetch } = makeEnv();
  const token = await authToken(env, fakeFetch);
  const hdr = { authorization: `Bearer ${token}` };

  assert.equal((await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 44.2 }), env, fakeFetch)).status, 401);

  const r1 = await (await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 50.1, place: 2, mode: 'daily' }, hdr), env, fakeFetch)).json();
  assert.equal(r1.ok, true);
  assert.equal(r1.rank, 1);
  assert.equal(r1.entries[0].me, true);
  assert.equal(r1.entries[0].n, 'Иван');
  const r2 = await (await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 44.2, place: 1, mode: 'daily' }, hdr), env, fakeFetch)).json();
  assert.equal(r2.rank, 1);
  assert.equal(r2.entries.length, 1);
  assert.equal(r2.entries[0].t, 44.2);
  const r3 = await (await handle(req('/api/runs', 'POST', { scope: 'daily:2026-12-28', time: 47.0, place: 1, mode: 'daily' }, hdr), env, fakeFetch)).json();
  assert.equal(r3.entries[0].t, 44.2, 'worse run must not replace best');

  const lb = await (await handle(req('/api/leaderboard?scope=daily%3A2026-12-28', 'GET'), env, fakeFetch)).json();
  assert.equal(lb.entries.length, 1);
  assert.equal(lb.entries[0].t, 44.2);
  assert.equal(lb.entries[0].me, undefined, 'anonymous board has no me flag');
  const lbMe = await (await handle(req('/api/leaderboard?scope=daily%3A2026-12-28', 'GET', undefined, hdr), env, fakeFetch)).json();
  assert.equal(lbMe.entries[0].me, true);
  assert.equal((await handle(req('/api/runs', 'POST', { scope: 'x', time: -5 }), env, fakeFetch)).status, 401);

  // Car + PR travel with the leaderboard row and are sanitized.
  const r4 = await (
    await handle(
      req('/api/runs', 'POST', { scope: 'weekly:2026-W52', time: 39.5, place: 1, mode: 'weekly', car: 'McLaren Artura', pr: 525 }, hdr),
      env,
      fakeFetch,
    )
  ).json();
  assert.equal(r4.entries[0].car, 'McLaren Artura');
  assert.equal(r4.entries[0].pr, 525);
  const lbCar = await (await handle(req('/api/leaderboard?scope=weekly%3A2026-W52', 'GET'), env, fakeFetch)).json();
  assert.equal(lbCar.entries[0].car, 'McLaren Artura');
  assert.equal(lbCar.entries[0].pr, 525);
  const rBad = await (
    await handle(req('/api/runs', 'POST', { scope: 'weekly:2026-W52', time: 40.5, place: 1, mode: 'weekly', car: '<script>', pr: 99999 }, hdr), env, fakeFetch)
  ).json();
  assert.equal(rBad.entries[0].car, 'McLaren Artura', 'worse run keeps stored best row');
  assert.equal(rBad.entries[0].pr, 525);
  const rSan = await (
    await handle(req('/api/runs', 'POST', { scope: 'weekly:2026-W52', time: 38.9, place: 1, mode: 'weekly', car: 'Ferrari\nF40', pr: 99999 }, hdr), env, fakeFetch)
  ).json();
  assert.equal(rSan.entries[0].car, 'FerrariF40');
  assert.equal(rSan.entries[0].pr, 1200);
});

test('health and config expose runtime settings and cache bot username', async () => {
  const { env, calls, fakeFetch } = makeEnv({ ADSGRAM_BLOCK_ID: '777', APP_URL: 'https://game.example/' });
  const health = await (await handle(req('/api/health', 'GET'), env, fakeFetch)).json();
  assert.deepEqual(health, { ok: true, bot: true, kv: false, appUrl: 'https://game.example/' });
  const c1 = await (await handle(req('/api/config', 'GET'), env, fakeFetch)).json();
  assert.equal(c1.bot, true);
  assert.equal(c1.botUsername, 'virazh_test_bot');
  assert.equal(c1.adsBlockId, '777');
  assert.equal(c1.appUrl, 'https://game.example/');
  const c2 = await (await handle(req('/api/config', 'GET'), env, fakeFetch)).json();
  assert.equal(c2.botUsername, 'virazh_test_bot');
  assert.equal(calls.filter((x) => x.url.includes('/getMe')).length, 1, 'getMe is cached in KV');
});

test('stars invoice is cosmetic-only and requires auth + bot token', async () => {
  const { env, fakeFetch, calls } = makeEnv();
  const token = await authToken(env, fakeFetch, 9, 'Ann');
  const hdr = { authorization: `Bearer ${token}` };
  const bad = await handle(req('/api/shop/invoice', 'POST', { itemId: 'car:supra' }, hdr), env, fakeFetch);
  assert.equal(bad.status, 400);
  assert.equal(CATALOG['car:supra'], undefined);
  const ok = await (await handle(req('/api/shop/invoice', 'POST', { itemId: 'neon:cyan' }, hdr), env, fakeFetch)).json();
  assert.equal(ok.ok, true);
  assert.equal(ok.invoiceLink, 'https://t.me/$test-invoice');
  const inv = calls.find((x) => x.url.includes('createInvoiceLink'));
  assert.equal(inv.body.currency, 'XTR');
  assert.equal(inv.body.prices[0].amount, CATALOG['neon:cyan'].price);
  assert.match(inv.body.payload, /^cosmetic:neon:cyan:9$/);
  const unauth = await handle(req('/api/shop/invoice', 'POST', { itemId: 'neon:cyan' }), env, fakeFetch);
  assert.equal(unauth.status, 401);
  const noToken = makeEnv({ BOT_TOKEN: '' });
  assert.equal((await handle(req('/api/shop/invoice', 'POST', { itemId: 'neon:cyan' }, hdr), noToken.env, noToken.fakeFetch)).status, 401);
});

test('telegram webhook validates pre_checkout and stores paid cosmetic', async () => {
  const { env, fakeFetch, calls } = makeEnv();
  await handle(req('/api/telegram/webhook', 'POST', { pre_checkout_query: { id: 'q1', currency: 'XTR', total_amount: 49, invoice_payload: 'cosmetic:paint:aurora:9' } }), env, fakeFetch);
  let ans = calls.filter((x) => x.url.endsWith('/answerPreCheckoutQuery')).at(-1);
  assert.equal(ans.body.ok, true);
  assert.equal(ans.body.pre_checkout_query_id, 'q1');
  await handle(req('/api/telegram/webhook', 'POST', { pre_checkout_query: { id: 'q2', currency: 'XTR', total_amount: 1, invoice_payload: 'cosmetic:paint:aurora:9' } }), env, fakeFetch);
  ans = calls.filter((x) => x.url.endsWith('/answerPreCheckoutQuery')).at(-1);
  assert.equal(ans.body.ok, false, 'wrong amount must be rejected');
  await handle(req('/api/telegram/webhook', 'POST', { pre_checkout_query: { id: 'q3', currency: 'XTR', total_amount: 15, invoice_payload: 'car:supra:9' } }), env, fakeFetch);
  ans = calls.filter((x) => x.url.endsWith('/answerPreCheckoutQuery')).at(-1);
  assert.equal(ans.body.ok, false, 'non-catalog payload must be rejected');

  await handle(req('/api/telegram/webhook', 'POST', { message: { successful_payment: { currency: 'XTR', total_amount: 49, invoice_payload: 'cosmetic:paint:aurora:9' } } }), env, fakeFetch);
  await handle(req('/api/telegram/webhook', 'POST', { message: { successful_payment: { currency: 'XTR', total_amount: 49, invoice_payload: 'cosmetic:paint:aurora:9' } } }), env, fakeFetch);
  const token = await authToken(env, fakeFetch, 9, 'Ann');
  const owned = await (await handle(req('/api/owned', 'GET', undefined, { authorization: `Bearer ${token}` }), env, fakeFetch)).json();
  assert.deepEqual(owned.items, ['paint:aurora']);
});

test('webhook secret token is enforced when configured', async () => {
  const { env, fakeFetch } = makeEnv({ WEBHOOK_SECRET: 's3cret' });
  const update = { pre_checkout_query: { id: 'q1', currency: 'XTR', total_amount: 49, invoice_payload: 'cosmetic:paint:aurora:9' } };
  assert.equal((await handle(req('/api/telegram/webhook', 'POST', update), env, fakeFetch)).status, 401);
  assert.equal((await handle(req('/api/telegram/webhook', 'POST', update, { 'x-telegram-bot-api-secret-token': 'nope' }), env, fakeFetch)).status, 401);
  assert.equal((await handle(req('/api/telegram/webhook', 'POST', update, { 'x-telegram-bot-api-secret-token': 's3cret' }), env, fakeFetch)).status, 200);
});

test('/start replies with a WebApp button carrying startapp payload', async () => {
  const { env, fakeFetch, calls } = makeEnv({ APP_URL: 'https://game.example/' });
  await handle(req('/api/telegram/webhook', 'POST', { message: { chat: { id: 42 }, text: '/start u1.12345' } }), env, fakeFetch);
  const msg = calls.find((x) => x.url.endsWith('/sendMessage'));
  assert.equal(msg.body.chat_id, 42);
  const btn = msg.body.reply_markup.inline_keyboard[0][0];
  assert.equal(btn.web_app.url, 'https://game.example/?startapp=u1.12345');
  assert.ok(btn.text.length > 0);
  await handle(req('/api/telegram/webhook', 'POST', { message: { chat: { id: 42 }, text: '/start' } }), env, fakeFetch);
  const msg2 = calls.filter((x) => x.url.endsWith('/sendMessage')).at(-1);
  assert.equal(msg2.body.reply_markup.inline_keyboard[0][0].web_app.url, 'https://game.example/');
  await handle(req('/api/telegram/webhook', 'POST', { message: { chat: { id: 42 }, text: 'привет' } }), env, fakeFetch);
  assert.equal(calls.filter((x) => x.url.endsWith('/sendMessage')).length, 2, 'plain messages are ignored');
});

test('setupBot registers webhook, menu button and commands', async () => {
  const calls = [];
  const fakeFetch = async (url, init) => {
    const method = String(url).split('/').pop();
    const body = JSON.parse(init.body);
    calls.push({ method, body });
    if (method === 'getMe') return new Response(JSON.stringify({ ok: true, result: { username: 'virazh_bot' } }), { status: 200 });
    return new Response(JSON.stringify({ ok: true, result: true }), { status: 200 });
  };
  const res = await setupBot({
    token: BOT,
    apiBase: 'https://tg.example',
    webhookUrl: 'https://api.example/api/telegram/webhook',
    appUrl: 'https://game.example/',
    secret: 'hook-secret',
    fetchImpl: fakeFetch,
  });
  assert.equal(res.username, 'virazh_bot');
  assert.deepEqual(calls.map((c) => c.method), ['getMe', 'setWebhook', 'setChatMenuButton', 'setMyCommands']);
  assert.equal(calls[1].body.url, 'https://api.example/api/telegram/webhook');
  assert.equal(calls[1].body.secret_token, 'hook-secret');
  assert.deepEqual(calls[1].body.allowed_updates, ['message', 'pre_checkout_query']);
  assert.equal(calls[2].body.menu_button.web_app.url, 'https://game.example/');
  assert.equal(calls[3].body.commands[0].command, 'start');
  await assert.rejects(() => setupBot({ token: BOT, webhookUrl: 'x' }), /APP_URL/);
});

test('unknown routes return 404', async () => {
  const { env, fakeFetch } = makeEnv();
  const res = await handle(req('/api/nope', 'GET'), env, fakeFetch);
  assert.equal(res.status, 404);
});
