// One-shot Telegram bot setup for the serverless backend.
// Usage:
//   BOT_TOKEN=123:ABC API_URL=https://virazh3d-api.<sub>.workers.dev \
//   APP_URL=https://lokiloop.github.io/virazh-3d/ WEBHOOK_SECRET=... node server/setup.mjs
import { pathToFileURL } from 'node:url';

const TG_DEFAULT_BASE = 'https://api.telegram.org';

export async function setupBot({ token, apiBase = TG_DEFAULT_BASE, webhookUrl, appUrl, secret = '', fetchImpl = fetch } = {}) {
  if (!token) throw new Error('BOT_TOKEN is required');
  if (!webhookUrl) throw new Error('API_URL (or WEBHOOK_URL) is required');
  if (!appUrl) throw new Error('APP_URL is required');
  const base = String(apiBase).replace(/\/+$/, '');
  const call = async (method, payload = {}) => {
    const res = await fetchImpl(`${base}/bot${token}/${method}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await res.json().catch(() => ({}));
    if (!data.ok) throw new Error(`${method}: ${data.description ?? 'Telegram API error'}`);
    return data.result;
  };
  const me = await call('getMe');
  const hook = await call('setWebhook', {
    url: webhookUrl,
    allowed_updates: ['message', 'pre_checkout_query'],
    ...(secret ? { secret_token: secret } : {}),
  });
  const menu = await call('setChatMenuButton', {
    menu_button: { type: 'web_app', text: 'ИГРАТЬ', web_app: { url: appUrl } },
  });
  const commands = await call('setMyCommands', {
    commands: [{ command: 'start', description: 'Запустить VELOCITY X: NITRO RUSH' }],
  });
  return { username: me?.username ?? '', webhook: hook, menu, commands };
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) {
  const token = process.env.BOT_TOKEN ?? '';
  const api = (process.env.API_URL ?? '').replace(/\/+$/, '');
  const webhookUrl = process.env.WEBHOOK_URL || (api ? `${api}/api/telegram/webhook` : '');
  const appUrl = process.env.APP_URL || 'https://lokiloop.github.io/virazh-3d/';
  const secret = process.env.WEBHOOK_SECRET ?? '';
  try {
    const res = await setupBot({ token, apiBase: process.env.TELEGRAM_API_BASE, webhookUrl, appUrl, secret });
    console.log(JSON.stringify({ ok: true, username: res.username, webhook: res.webhook, menu: res.menu, commands: res.commands }));
    if (res.username) console.log(`Бот @${res.username}: /start и кнопка меню «ИГРАТЬ» ведут в Mini App.`);
    if (secret) console.log('Webhook secret совпадает с секретом воркера (WEBHOOK_SECRET).');
  } catch (e) {
    console.error('setup failed:', e.message);
    process.exit(1);
  }
}
