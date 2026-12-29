// Hub overlays: daily track, weekly tournament, season pass + missions, cosmetic shop,
// community seed tracks / challenge accept / replays, settings and share flow.

import { wasmSeedInfoJson, type SeedInfo } from './api';
import { uiCue } from './audio';
import { el, fmtTime, hide, isTouch, show } from './dom';
import {
  PASS_TIERS,
  SHOP,
  buildReplay,
  buyItemWithCoins,
  cacheSeedInfo,
  claimMission,
  claimTier,
  dailyScope,
  dailySeed,
  dailyState,
  dailyTarget,
  dayKey,
  EVENTS,
  eventGoalText,
  readEventState,
  fmtCoins,
  importReplay,
  missionProgress,
  parseReplay,
  publishTrack,
  readBoard,
  readCoinsSafe,
  readCommunity,
  readGhost,
  readSeason,
  readSettings,
  seedInfo,
  seedInvite,
  shareLandingUrl,
  trackMetric,
  voteTrack,
  weeklyScope,
  weeklySeed,
  weeklyState,
  weekKey,
  writeSettings,
  type BoardEntry,
  type RaceSummary,
  type Settings,
} from './meta';
import { createStarsInvoice, fetchLeaderboard, onlineConfigured, openInvoiceUrl, serverConfigured, syncOwned, telegramShareUrl } from './online';
import { AD_DAILY_LIMIT, AD_REWARD_COINS, adOutcomeMessage, adsAvailable, readAdsState, watchRewardedAd } from './ads';
import { mapInfo, syncBackButton } from './menu';
import { state } from './state';
import { inTelegram, tg } from './telegram';

export type HubKind = 'daily' | 'weekly' | 'events' | 'season' | 'shop' | 'community' | 'settings' | 'share';

export type HubActions = {
  startDaily: () => void;
  startWeekly: () => void;
  startSeed: (seed: number) => void;
  startEvent: (id: string) => void;
  startChallenge: (code: string) => void;
  applySettings: () => void;
  refreshMenu: () => void;
  currentReplay: () => { map: number; seed: number | null; time: number; scope: string; mode: string; samples: [number, number, number, number][] } | null;
};

let actions: HubActions | null = null;
let currentKind: HubKind | null = null;
let currentSummary: RaceSummary | null = null;
let hubReturnFocus: HTMLElement | null = null;

function h<K extends keyof HTMLElementTagNameMap>(tag: K, cls = '', text?: string): HTMLElementTagNameMap[K] {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text !== undefined) n.textContent = text;
  return n;
}
function btn(label: string, cls: string, fn: () => void): HTMLButtonElement {
  const b = h('button', cls || 'btn btn-ghost', label);
  b.type = 'button';
  b.addEventListener('click', fn);
  return b;
}
function copyText(text: string): Promise<boolean> {
  if (navigator.clipboard?.writeText) return navigator.clipboard.writeText(text).then(() => true).catch(() => false);
  return Promise.resolve(false);
}

function trackLabel(seed: number): SeedInfo {
  const cached = seedInfo(seed);
  if (cached) return cached;
  try {
    const info = JSON.parse(wasmSeedInfoJson(seed >>> 0)) as SeedInfo;
    cacheSeedInfo(info);
    return info;
  } catch {
    return { id: seed >>> 0, name: `Трасса #${seed >>> 0}`, tagline: 'Трасса сообщества', length: 2500, biome: 'neon', accent: '#2de2ff' };
  }
}

function boardRow(e: BoardEntry, idx: number, me = false): HTMLElement {
  const row = h('div', 'hub-row' + (me ? ' me' : ''));
  const meta = e.pr || e.car ? `${e.car ? `${e.car} · ` : ''}${e.pr ? `PR ${e.pr}` : ''}`.replace(/ · $/, '') : '';
  row.append(h('span', 'rank', String(idx + 1)), h('span', 'who', e.n));
  if (meta) row.append(h('span', 'meta', meta));
  row.append(h('span', 'tm', fmtTime(e.t)));
  return row;
}

async function renderBoard(host: HTMLElement, scope: string, limit = 8) {
  const local = readBoard(scope).slice(0, limit);
  const paint = (rows: (BoardEntry & { me?: boolean })[], online: boolean) => {
    host.textContent = '';
    if (!rows.length) {
      host.append(h('div', 'hub-empty', online ? 'Онлайн-лидерборд пуст — стань первым!' : 'Пока нет результатов. Пройди заезд!'));
      return;
    }
    rows.slice(0, limit).forEach((e, i) =>
      host.append(boardRow({ n: e.n, t: e.t, ts: e.ts ?? 0, car: e.car, pr: e.pr }, i, !!e.me || e.n === 'ТЫ')),
    );
  };
  paint(local, false);
  const online = await fetchLeaderboard(scope);
  if (online !== null && host.isConnected && currentKind && !el.hub.classList.contains('hidden')) {
    paint(online, true);
  }
}

function renderDaily(body: HTMLElement) {
  const seed = dailySeed();
  const info = trackLabel(seed);
  const target = dailyTarget(info.length);
  const st = dailyState();
  const scope = dailyScope();
  const g = readGhost(scope);
  const hero = h('div', 'hub-hero');
  const left = h('div');
  left.append(h('h3', '', info.name), h('small', '', `${Math.round(info.length)} м · ${BIOME_RU[info.biome] ?? info.biome} · ${dayKey()}`));
  hero.append(
    left,
    btn(st.done ? 'ЕЩЁ ЗАЕЗД' : 'ЕХАТЬ', 'btn btn-primary', () => {
      uiCue('confirm');
      actions?.startDaily();
    }),
  );
  body.append(hero);
  const stats = h('div', 'hub-stats');
  const addStat = (label: string, val: string) => {
    const c = h('div', 'hub-stat');
    c.append(h('small', '', label), h('b', '', val));
    stats.append(c);
  };
  addStat('ЦЕЛЬ ДНЯ', fmtTime(target));
  addStat('ТВОЙ ЛУЧШИЙ', st.best ? fmtTime(st.best) : '—');
  addStat('ЦЕЛЬ ВЗЯТА', st.targetBeaten ? 'ДА' : 'НЕТ');
  addStat('ЗА ЦЕЛЬ', st.targetBeaten ? 'ПОЛУЧЕНО' : '+500 МОНЕТ');
  body.append(stats);
  body.append(h('p', '', 'Трасса дня одинакова для всех игроков. Обгоняй призрака цели, бей рекорд и поднимайся в лидерборде. Число попыток не ограничено.'));
  const boardCard = h('div', 'hub-card');
  boardCard.append(h('h4', '', 'ЛИДЕРБОРД ДНЯ'));
  const board = h('div', 'hub-list');
  boardCard.append(board);
  body.append(boardCard);
  void renderBoard(board, scope);
  const act = h('div', 'hub-actions hub-footer');
  act.append(
    btn('ПРИГЛАСИТЬ В ЧАТ', 'btn btn-ghost', () => {
      void shareInvite(seed, `Трасса дня ${dayKey()}: ${info.name}. Побей моё время ${st.best ? fmtTime(st.best) : ''}!`);
    }),
    btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()),
  );
  body.append(act);
  if (g) body.append(h('p', '', `Твой призрак на трассе: ${fmtTime(g.time)}`));
}

function renderWeekly(body: HTMLElement) {
  const seed = weeklySeed();
  const info = trackLabel(seed);
  const scope = weeklyScope();
  const st = weeklyState();
  const g = readGhost(scope);
  const hero = h('div', 'hub-hero');
  const left = h('div');
  left.append(h('h3', '', info.name), h('small', '', `ТУРНИР НЕДЕЛИ ${weekKey()} · ${Math.round(info.length)} м · топ-100`));
  hero.append(
    left,
    btn('ЕХАТЬ', 'btn btn-primary', () => {
      uiCue('confirm');
      actions?.startWeekly();
    }),
  );
  body.append(hero);
  const stats = h('div', 'hub-stats');
  for (const [label, val] of [
    ['ЗАЕЗДОВ', String(st.runs)],
    ['ЛУЧШЕЕ ВРЕМЯ', st.best ? fmtTime(st.best) : '—'],
    ['ПРИЗРАК', g ? fmtTime(g.time) : '—'],
    ['ФОРМАТ', 'ТОП-100'],
  ] as const) {
    const c = h('div', 'hub-stat');
    c.append(h('small', '', label), h('b', '', val));
    stats.append(c);
  }
  body.append(stats);
  body.append(h('p', '', 'Карта недели одна для всех. Каждый заезд обновляет лучшее время и призрака; топ-100 получает косметику пропуска.'));
  const card = h('div', 'hub-card');
  card.append(h('h4', '', 'ТОП ТУРНИРА'));
  const list = h('div', 'hub-list');
  card.append(list);
  body.append(card);
  void renderBoard(list, scope, 10);
  const act = h('div', 'hub-actions hub-footer');
  act.append(
    btn('ВЫЗВАТЬ ДРУЗЕЙ', 'btn btn-ghost', () => {
      void shareInvite(seed, `Турнир недели ${weekKey()}: ${info.name}. Мой результат ${st.best ? fmtTime(st.best) : '—'} — побей!`);
    }),
    btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()),
  );
  body.append(act);
}

function renderEvents(body: HTMLElement) {
  const day = dayKey();
  const st = readEventState(day);
  const intro = h('div', 'hub-hero');
  const left = h('div');
  left.append(h('h3', '', 'ЕЖЕДНЕВНЫЕ СОБЫТИЯ'), h('small', '', `Награды раз в день · сброс ${day}`));
  intro.append(left, h('span', 'hub-tag gold', `${st.done.length}/${EVENTS.length}`));
  body.append(intro);
  body.append(h('p', '', 'Особые правила на фиксированных трассах. Выполни цель — получи монеты и XP сезона один раз в день.'));
  for (const ev of EVENTS) {
    const done = st.done.includes(ev.id);
    const best = st.best[ev.id];
    const card = h('div', 'event-card hub-card' + (done ? ' done' : ''));
    const head = h('div', 'event-head');
    const tt = h('div');
    tt.append(
      h('h4', '', `${ev.title}${done ? ' · ВЫПОЛНЕНО ✓' : ''}`),
      h('small', '', `${mapInfo(ev.map)?.name ?? `Трасса ${ev.map}`} · ${eventGoalText(ev)}`),
    );
    head.append(tt);
    const reward = h('div', 'event-reward');
    reward.append(h('b', '', `+${ev.rewardCoins} МОНЕТ`), h('small', '', `+${ev.rewardXp} XP`));
    head.append(reward);
    card.append(head, h('p', '', ev.desc));
    const foot = h('div', 'event-foot');
    foot.append(h('small', '', best ? `ЛУЧШЕЕ ВРЕМЯ: ${fmtTime(best)}` : 'ЛУЧШЕЕ ВРЕМЯ: —'));
    const go = btn(done ? 'ЕЩЁ ЗАЕЗД' : 'ЕХАТЬ', done ? 'btn btn-ghost' : 'btn btn-primary', () => {
      uiCue('confirm');
      actions?.startEvent(ev.id);
    });
    go.dataset.event = ev.id;
    foot.append(go);
    card.append(foot);
    body.append(card);
  }
  const act = h('div', 'hub-actions hub-footer');
  act.append(btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()));
  body.append(act);
}

function renderSeason(body: HTMLElement) {
  const st = readSeason();
  const next = PASS_TIERS.find((t) => t.xp > st.xp);
  const prevXp = [...PASS_TIERS].reverse().find((t) => t.xp <= st.xp)?.xp ?? 0;
  const span = next ? Math.max(1, next.xp - prevXp) : 1;
  const pct = next ? Math.min(100, ((st.xp - prevXp) / span) * 100) : 100;
  const hero = h('div', 'hub-hero');
  const left = h('div');
  left.append(h('h3', '', 'ПРОПУСК СЕЗОНА'), h('small', '', `${st.xp} XP · до награды ${next ? next.xp - st.xp : 0} XP · 4 недели`));
  hero.append(left, h('span', 'hub-tag gold', `${st.claimed.length}/${PASS_TIERS.length}`));
  body.append(hero);
  const xp = h('div', 'season-xp');
  const fill = h('i');
  fill.style.width = `${pct}%`;
  xp.append(fill);
  body.append(xp);
  body.append(h('p', '', 'Пропуск бесплатный и косметический: не ускоряет машины и не блокирует трассы. XP дают заезды, победы и дрифт.'));
  const track = h('div', 'season-track');
  for (const t of PASS_TIERS) {
    const reached = st.xp >= t.xp;
    const claimed = st.claimed.includes(t.tier);
    const card = h('div', 'season-tier' + (reached ? ' reached' : ' locked') + (claimed ? ' claimed' : ''));
    card.append(h('b', '', `ТИР ${t.tier}`), h('span', '', t.label), h('small', '', `${t.xp} XP`));
    const b = btn(claimed ? 'ПОЛУЧЕНО' : reached ? 'ЗАБРАТЬ' : `🔒 ${t.xp} XP`, 'btn btn-ghost', () => {
      if (claimTier(t.tier)) {
        uiCue('confirm');
        actions?.refreshMenu();
        openHub('season');
      } else uiCue('deny');
    });
    b.disabled = claimed || !reached;
    b.dataset.tier = String(t.tier);
    card.append(b);
    track.append(card);
  }
  body.append(track);
  const mCard = h('div', 'hub-card');
  mCard.append(h('h4', '', 'МИССИИ ДНЯ'));
  for (const m of missionProgress()) {
    const row = h('div', 'mission-row');
    const txt = h('span', 'm-txt', m.text);
    const bar = h('span', 'm-bar');
    const bf = h('i');
    bf.style.width = `${Math.min(100, (m.progress / m.target) * 100)}%`;
    bar.append(bf);
    const done = m.progress >= m.target;
    row.append(txt, h('small', '', `${m.progress}/${m.target}`), bar);
    const cb = btn(m.claimed ? '✓' : done ? `+${m.coins}` : '—', 'btn btn-ghost', () => {
      if (claimMission(m.id)) {
        uiCue('confirm');
        actions?.refreshMenu();
        openHub('season');
      } else uiCue('deny');
    });
    cb.disabled = m.claimed || !done;
    cb.dataset.mission = m.id;
    row.append(cb);
    mCard.append(row);
  }
  body.append(mCard);
  const act = h('div', 'hub-actions hub-footer');
  act.append(btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()));
  body.append(act);
}

function renderShop(body: HTMLElement) {
  const coins = readCoinsSafe();
  const status = h('div', 'hub-hero');
  const left = h('div');
  left.append(h('h3', '', 'МАГАЗИН'), h('small', '', 'Только косметика. Никаких машин за деньги, энергии и лутбоксов.'));
  const coinsTag = h('span', 'hub-tag gold', `${fmtCoins(coins)} МОНЕТ`);
  status.append(left, coinsTag);
  body.append(status);
  const hint = h('p', 'hub-hint', 'Telegram Stars: оплата косметики через инвойс бота. В веб-режиме без сервера доступны монеты.');
  body.append(hint);
  // Rewarded ad: +120 coins per view, 5 views per day, Adsgram SDK.
  const available = adsAvailable();
  const adState = readAdsState();
  const adCard = h('div', 'shop-ad');
  const adInfo = h('div', 'shop-ad-info');
  const adNote = h('small', '', available ? `Просмотрено сегодня: ${adState.watched} / ${AD_DAILY_LIMIT}` : 'Реклама пока недоступна. Загляни позже.');
  adInfo.append(h('b', '', `БОНУС ЗА РЕКЛАМУ · +${AD_REWARD_COINS} МОНЕТ`), adNote);
  const adBtn = btn(available ? (adState.left > 0 ? `СМОТРЕТЬ · +${AD_REWARD_COINS}` : 'ЛИМИТ НА СЕГОДНЯ') : 'РЕКЛАМА НЕДОСТУПНА', 'btn btn-primary', () => {
    if (!available) return;
    adBtn.disabled = true;
    adNote.textContent = 'Загружаем рекламу…';
    void watchRewardedAd().then((res) => {
      if (res === 'reward') {
        uiCue('confirm');
        actions?.refreshMenu();
        hint.textContent = adOutcomeMessage('reward');
      } else {
        uiCue('deny');
        hint.textContent = adOutcomeMessage(res);
      }
      const st = readAdsState();
      adNote.textContent = `Просмотрено сегодня: ${st.watched} / ${AD_DAILY_LIMIT}`;
      adBtn.textContent = st.left > 0 ? `СМОТРЕТЬ · +${AD_REWARD_COINS}` : 'ЛИМИТ НА СЕГОДНЯ';
      adBtn.disabled = st.left <= 0;
      coinsTag.textContent = `${fmtCoins(readCoinsSafe())} МОНЕТ`;
    });
  });
  adBtn.dataset.adReward = '1';
  if (!available || adState.left <= 0) adBtn.disabled = true;
  adCard.append(adInfo, adBtn);
  body.append(adCard);
  const grid = h('div', 'shop-grid');
  for (const item of SHOP) {
    const owned = shopOwned(item.id);
    const card = h('div', 'shop-card' + (owned ? ' owned' : ''));
    const sw = h('div', 'shop-swatch');
    sw.style.setProperty('--sw', item.hex);
    card.append(sw, h('b', '', item.name), h('small', '', item.desc));
    const btns = h('div', 'shop-btns');
    if (owned) {
      const ob = btn('КУПЛЕНО ✓', 'btn btn-ghost', () => {});
      ob.disabled = true;
      ob.dataset.owned = item.id;
      btns.append(ob);
    } else {
      const canCoins = coins >= item.coins;
      const cb = btn(`${fmtCoins(item.coins)} МОНЕТ`, canCoins ? 'btn btn-primary' : 'btn btn-ghost', () => {
        if (buyItemWithCoins(item.id)) {
          uiCue('confirm');
          actions?.refreshMenu();
          openHub('shop');
        } else {
          uiCue('deny');
          hint.textContent = `Не хватает ${fmtCoins(item.coins - readCoinsSafe())} монет. Играй заезды и миссии!`;
        }
      });
      cb.dataset.buyCoins = item.id;
      const sb = btn(`${item.stars} ★ STARS`, 'btn btn-ghost', () => {
        void (async () => {
          const res = await shopBuyStars(item.id);
          if (res.ok) {
            uiCue('confirm');
            actions?.refreshMenu();
            openHub('shop');
          } else {
            uiCue('deny');
            hint.textContent = res.reason ?? 'Оплата недоступна.';
          }
        })();
      });
      sb.dataset.buyStars = item.id;
      btns.append(cb, sb);
    }
    card.append(btns);
    grid.append(card);
  }
  body.append(grid);
  const act = h('div', 'hub-actions hub-footer');
  act.append(btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()));
  body.append(act);
}

function shopOwned(id: string): boolean {
  try {
    const raw = JSON.parse(localStorage.getItem('virazh3d.shop') || '[]') as unknown;
    return Array.isArray(raw) && raw.includes(id);
  } catch {
    return false;
  }
}

async function shopBuyStars(id: string): Promise<{ ok: boolean; reason?: string }> {
  if (!onlineConfigured()) {
    return { ok: false, reason: 'Оплата Stars доступна в Telegram, когда игра запущена в боте.' };
  }
  const inv = await createStarsInvoice(id);
  if (inv?.ok && inv.invoiceLink) {
    const opened = openInvoiceUrl(inv.invoiceLink, (status) => {
      if (status !== 'paid') return;
      void syncOwned().then((added) => {
        if (added.length) {
          uiCue('confirm');
          actions?.refreshMenu();
        }
      });
    });
    if (opened) return { ok: false, reason: 'Счёт открыт в Telegram — после оплаты косметика появится здесь.' };
    return { ok: false, reason: 'Не удалось открыть счёт Telegram.' };
  }
  return { ok: false, reason: inv?.reason === 'NO_BOT_TOKEN' ? 'Бот не настроен на сервере.' : 'Сервер оплаты недоступен.' };
}

function renderCommunity(body: HTMLElement) {
  const card = h('div', 'hub-card');
  card.append(h('h4', '', 'ГЕНЕРАТОР ТРАСС'));
  card.append(h('p', '', 'Каждый сид собирает уникальную трассу из 16 секторов. Поделись сидом — друг проедет ту же трассу.'));
  const row = h('div', 'hub-actions');
  const seedInput = h('input');
  seedInput.type = 'number';
  seedInput.min = '0';
  seedInput.max = '4294967295';
  seedInput.value = String(state.raceSeed ?? 2026);
  seedInput.dataset.seedInput = '1';
  seedInput.className = 'hub-input';
  seedInput.placeholder = 'Сиид, напр. 2026';
  seedInput.inputMode = 'numeric';
  seedInput.setAttribute('aria-label', 'Сиид трассы');
  const readSeed = () => Math.max(0, Math.floor(Number(seedInput.value) || 0));
  const ride = btn('ЕХАТЬ', 'btn btn-primary', () => {
    uiCue('confirm');
    actions?.startSeed(readSeed());
  });
  ride.dataset.seedRide = '1';
  const rnd = btn('СЛУЧАЙНЫЙ', 'btn btn-ghost', () => {
    seedInput.value = String((Math.floor(Math.random() * 0x7fffffff) ^ (Date.now() & 0x7fffffff)) >>> 0);
  });
  const publish = btn('ОПУБЛИКОВАТЬ', 'btn btn-ghost', () => {
    const v = readSeed();
    const info = trackLabel(v);
    publishTrack({ seed: v, name: info.name, author: 'ТЫ', length: info.length, biome: info.biome, accent: info.accent });
    uiCue('confirm');
    openHub('community');
  });
  publish.dataset.seedPublish = '1';
  const invite = btn('ВЫЗОВ В ЧАТ', 'btn btn-ghost', () => {
    const v = readSeed();
    const info = trackLabel(v);
    void shareInvite(v, `Трасса #${v} «${info.name}» (${Math.round(info.length)} м). Попробуй побить моё время!`);
  });
  row.append(seedInput, ride, rnd, publish, invite);
  card.append(row);
  body.append(card);

  const gal = h('div', 'hub-card');
  gal.append(h('h4', '', 'ГАЛЕРЕЯ ТРАСС СООБЩЕСТВА'));
  const list = h('div', 'hub-list');
  const tracks = readCommunity();
  if (!tracks.length) list.append(h('div', 'hub-empty', 'Пока пусто. Сгенерируй трассу и опубликуй первой!'));
  for (const t of tracks.slice(0, 8)) {
    const r = h('div', 'hub-row');
    r.append(h('span', 'rank', `#${t.seed}`), h('span', 'who', `${t.name} · ${Math.round(t.length)} м · ${t.biome}`), h('span', 'tm', `▲ ${t.votes}`));
    const v = btn('ГОЛОС', 'btn btn-ghost', () => {
      voteTrack(t.seed);
      uiCue('click');
      openHub('community');
    });
    v.dataset.vote = String(t.seed);
    const go = btn('ЕХАТЬ', 'btn btn-ghost', () => {
      uiCue('confirm');
      actions?.startSeed(t.seed);
    });
    go.dataset.gallerySeed = String(t.seed);
    r.append(v, go);
    list.append(r);
  }
  gal.append(list);
  body.append(gal);

  const ch = h('div', 'hub-card');
  ch.append(h('h4', '', 'ВЫЗОВ ПО КОДУ'));
  ch.append(h('p', '', 'Вставь код друга (c1.… или u1.…) или загрузи повтор .json.'));
  const codeInput = h('input');
  codeInput.className = 'hub-input';
  codeInput.placeholder = 'c1.0.… / u1.…';
  codeInput.dataset.codeInput = '1';
  codeInput.setAttribute('aria-label', 'Код вызова или повтора');
  const accept = btn('ПРИНЯТЬ ВЫЗОВ', 'btn btn-primary', () => {
    const code = codeInput.value.trim();
    if (!code) return;
    actions?.startChallenge(code);
  });
  accept.dataset.acceptCode = '1';
  ch.append(codeInput);
  const rrow = h('div', 'hub-actions');
  rrow.append(accept);
  const msg = h('p', 'hub-hint', '');
  const rep = btn('СКАЧАТЬ ПОВТОР', 'btn btn-ghost', () => {
    const r = actions?.currentReplay();
    if (!r) {
      uiCue('deny');
      msg.textContent = 'Сначала проедь заезд — повтор появится после финиша.';
      return;
    }
    const file = buildReplay(r.scope, r.mode, r.time, r.map, r.seed, r.samples);
    const blob = new Blob([JSON.stringify(file)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `vx-replay-${r.mode}-${r.time.toFixed(2)}.json`;
    a.click();
    window.setTimeout(() => URL.revokeObjectURL(a.href), 4000);
    msg.textContent = 'Повтор сохранён в загрузки.';
  });
  rep.dataset.replayDownload = '1';
  const imp = btn('ЗАГРУЗИТЬ ПОВТОР', 'btn btn-ghost', () => {
    const inp = document.createElement('input');
    inp.type = 'file';
    inp.accept = 'application/json,.json';
    inp.addEventListener('change', () => {
      const f = inp.files?.[0];
      if (!f) return;
      void f.text().then((txt) => {
        const parsed = parseReplay(txt);
        if (!parsed) {
          uiCue('deny');
          msg.textContent = 'Файл повтора повреждён.';
          return;
        }
        const res = importReplay(txt);
        if (res.ok) {
          uiCue('confirm');
          msg.textContent = `Повтор загружен: ${fmtTime(parsed.time)}. Призрак сохранён для заезда.`;
        } else {
          uiCue('deny');
          msg.textContent = 'Не удалось импортировать повтор.';
        }
      });
    });
    inp.click();
  });
  imp.dataset.replayImport = '1';
  rrow.append(rep, imp);
  ch.append(rrow, msg);
  body.append(ch);
  const act = h('div', 'hub-actions hub-footer');
  act.append(btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()));
  body.append(act);
}

function renderSettings(body: HTMLElement) {
  const s = readSettings();
  const save = (next: Partial<Settings>) => {
    writeSettings({ ...readSettings(), ...next });
    actions?.applySettings();
    openHub('settings');
  };
  const qCard = h('div', 'hub-card');
  qCard.append(h('h4', '', 'ГРАФИКА'));
  const qRow = h('div', 'setting-row');
  qRow.append(h('span', '', 'КАЧЕСТВО'));
  const seg = h('div', 'seg');
  for (const [val, label] of [
    ['auto', 'АВТО'],
    ['low', 'НИЗК'],
    ['med', 'СРЕДН'],
    ['high', 'МАКС'],
  ] as const) {
    const b = btn(label, s.quality === val ? 'on' : '', () => {
      uiCue('click');
      save({ quality: val });
    });
    b.dataset.quality = val;
    seg.append(b);
  }
  qRow.append(seg);
  qCard.append(qRow);
  const addToggle = (label: string, key: 'reduceShake' | 'reduceFlash' | 'hd', data: string) => {
    const r = h('div', 'setting-row');
    r.append(h('span', '', label));
    const b = btn(readSettings()[key] ? 'ВКЛ' : 'ВЫКЛ', readSettings()[key] ? 'btn btn-primary' : 'btn btn-ghost', () => {
      uiCue('click');
      save({ [key]: !readSettings()[key] });
    });
    b.dataset.setting = data;
    r.append(b);
    qCard.append(r);
  };
  addToggle('HD-ГРАФИКА', 'hd', 'hd');
  addToggle('МЕНЬШЕ ТРЯСКИ', 'reduceShake', 'reduceShake');
  addToggle('МЕНЬШЕ ВСПЫШЕК', 'reduceFlash', 'reduceFlash');
  qCard.append(
    h(
      'p',
      '',
      onlineConfigured()
        ? 'Онлайн-режим подключён.'
        : serverConfigured()
          ? 'Онлайн-сервер доступен, но Telegram-бот ещё не настроен: доски и Stars работают локально.'
          : 'Онлайн-режим недоступен: лидерборды, челленджи и Stars работают локально.',
    ),
  );
  body.append(qCard);
  const raceCard = h('div', 'hub-card');
  raceCard.dataset.card = 'race';
  raceCard.append(h('h4', '', 'ЗАЕЗД'));
  const lapRow = h('div', 'setting-row');
  lapRow.append(h('span', '', 'КРУГИ'));
  const lapSeg = h('div', 'seg');
  for (const n of [1, 2, 3, 4, 5, 7, 10]) {
    const b = btn(String(n), s.laps === n ? 'on' : '', () => {
      uiCue('click');
      save({ laps: n });
    });
    b.dataset.laps = String(n);
    lapSeg.append(b);
  }
  lapRow.append(lapSeg);
  raceCard.append(lapRow);
  const diffRow = h('div', 'setting-row');
  diffRow.append(h('span', '', 'СЛОЖНОСТЬ'));
  const diffSeg = h('div', 'seg');
  for (const [val, label] of [
    ['easy', 'ЛЕГКО'],
    ['normal', 'НОРМА'],
    ['hard', 'СЛОЖНО'],
    ['extreme', 'ЭКСТРИМ'],
  ] as const) {
    const b = btn(label, s.difficulty === val ? 'on' : '', () => {
      uiCue('click');
      save({ difficulty: val });
    });
    b.dataset.difficulty = val;
    diffSeg.append(b);
  }
  diffRow.append(diffSeg);
  raceCard.append(diffRow);
  raceCard.append(h('p', '', 'Длина заезда: 1–10 кругов. Рекорды, звёзды и призрак сохраняются только в заезде на 1 круг; трассы дня, турнир, вызовы и события всегда 1 круг.'));
  raceCard.append(h('p', '', 'Сложность меняет скорость и агрессию соперников: на «Сложно» и «Экстрим» боты таранят, блокируют и используют нитро.'));
  body.append(raceCard);
  const zone = h('div', 'hub-card');
  zone.dataset.card = 'zone';
  zone.append(h('h4', '', 'ИГРОВАЯ ЗОНА'));
  const addSeg = (label: string, key: 'controls' | 'controlsSize', data: string, values: [string, string][]) => {
    const r = h('div', 'setting-row');
    r.append(h('span', '', label));
    const seg = h('div', 'seg');
    for (const [val, text] of values) {
      const b = btn(text, s[key] === val ? 'on' : '', () => {
        uiCue('click');
        save({ [key]: val } as Partial<Settings>);
      });
      b.dataset[data] = val;
      seg.append(b);
    }
    r.append(seg);
    zone.append(r);
  };
  addSeg('КНОПКИ ТОРМОЗ / НИТРО', 'controls', 'controls', [
    ['right', 'СПРАВА'],
    ['left', 'СЛЕВА'],
    ['split', 'ПО БОКАМ'],
  ]);
  addSeg('РАЗМЕР КНОПОК', 'controlsSize', 'ctlSize', [
    ['s', 'S'],
    ['m', 'M'],
    ['l', 'L'],
  ]);
  const zoneToggles: [string, 'hudMinimap' | 'hudPlayer' | 'hudTags' | 'hudHints', string][] = [
    ['МИНИ-КАРТА', 'hudMinimap', 'minimap'],
    ['ПЛЕЕР В ГОНКЕ', 'hudPlayer', 'player'],
    ['ТЕГИ ДРИФТ / НИТРО', 'hudTags', 'tags'],
    ['ПОДСКАЗКИ', 'hudHints', 'hints'],
  ];
  for (const [label, key, data] of zoneToggles) {
    const r = h('div', 'setting-row');
    r.append(h('span', '', label));
    const on = readSettings()[key];
    const b = btn(on ? 'ВКЛ' : 'ВЫКЛ', on ? 'btn btn-primary' : 'btn btn-ghost', () => {
      uiCue('click');
      save({ [key]: !readSettings()[key] });
    });
    b.dataset.zone = data;
    r.append(b);
    zone.append(r);
  }
  zone.append(h('p', '', isTouch ? 'Кнопки тормоза и нитро, их размер и элементы на экране заезда.' : 'Раскладка и размер кнопок применяются на сенсорных устройствах; элементы скрываются и на клавиатуре.'));
  body.append(zone);
  const info = h('div', 'hub-card');
  info.append(h('h4', '', 'УПРАВЛЕНИЕ'));
  info.append(h('p', '', isTouch ? 'Руль: держи левую или правую половину экрана. Дрифт: тап тормоза в повороте. Нитро: свайп вверх по кнопке или тап. Акселерометр — в паузе.' : 'Руль: ← → / A D. Тормоз: Shift / ↓. Дрифт: нажми тормоз в повороте. Нитро: Space. P — фоторежим, Esc — пауза.'));
  info.append(h('p', '', 'Онбординг и подсказки:'));
  info.append(
    btn('ПОКАЗАТЬ ОБУЧЕНИЕ', 'btn btn-ghost', () => {
      try {
        localStorage.removeItem('virazh3d.onboard');
      } catch {
        /* ignore */
      }
      closeHub(false);
      showOnboarding();
    }),
  );
  body.append(info);
  const act = h('div', 'hub-actions hub-footer');
  act.append(btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()));
  body.append(act);
}

function buildShareCanvas(summary: RaceSummary): HTMLCanvasElement | null {
  const c = document.createElement('canvas');
  c.width = 900;
  c.height = 506;
  c.className = 'share-preview';
  const g = c.getContext('2d');
  if (!g) return null;
  const grad = g.createLinearGradient(0, 0, 900, 506);
  grad.addColorStop(0, '#0a0722');
  grad.addColorStop(0.55, '#2a0b4a');
  grad.addColorStop(1, '#ff2d95');
  g.fillStyle = grad;
  g.fillRect(0, 0, 900, 506);
  g.fillStyle = 'rgba(45,226,255,0.25)';
  g.beginPath();
  g.moveTo(0, 380);
  g.lineTo(900, 240);
  g.lineTo(900, 506);
  g.lineTo(0, 506);
  g.fill();
  g.fillStyle = '#ffd44d';
  g.font = 'italic 900 34px Arial Black, Arial, sans-serif';
  g.fillText('VELOCITY X: NITRO RUSH', 48, 70);
  g.fillStyle = '#ffffff';
  const title = String(summary.mapName).toUpperCase();
  let titleSize = 72;
  g.font = `italic 900 ${titleSize}px Arial Black, Arial, sans-serif`;
  while (titleSize > 30 && g.measureText(title).width > 804) {
    titleSize -= 4;
    g.font = `italic 900 ${titleSize}px Arial Black, Arial, sans-serif`;
  }
  g.fillText(title, 48, 180);
  g.font = '900 110px Arial Black, Arial, sans-serif';
  g.fillStyle = '#2de2ff';
  g.fillText(summary.time.toFixed(2), 48, 320);
  g.font = '800 28px Arial, sans-serif';
  g.fillStyle = '#ffffff';
  g.fillText(`МЕСТО ${summary.place} · ДРИФТ ${summary.drift.toFixed(1)} С · СБИЛ ${summary.takedowns}`, 48, 382);
  g.fillStyle = 'rgba(255,255,255,0.75)';
  g.font = '700 20px monospace';
  g.fillText(summary.challengeCode ? summary.challengeCode.slice(0, 44) : 'ЗАЕЗД БЕЗ КОДА', 48, 440);
  g.fillStyle = '#ffd44d';
  g.fillText('ПОБЕЙ МОЙ ЗАЕЗД ▸', 640, 440);
  return c;
}

function renderShare(body: HTMLElement, summary: RaceSummary) {
  const card = h('div', 'hub-card');
  card.append(h('h4', '', 'КАРТОЧКА ЗАЕЗДА'));
  const cv = buildShareCanvas(summary);
  if (cv) card.append(cv);
  body.append(card);
  const url = shareLandingUrl(summary.challengeCode);
  const txt = h('p', '', summary.challengeCode ? `Код вызова: ${summary.challengeCode}` : 'Код вызова недоступен.');
  const linkP = h('p', 'hub-url', url);
  const det = document.createElement('details');
  det.className = 'hub-details';
  const sum = document.createElement('summary');
  sum.textContent = 'КОД И ССЫЛКА';
  det.append(sum, txt, linkP);
  body.append(det);
  const act = h('div', 'hub-actions hub-footer');
  const send = btn(inTelegram ? 'ОТПРАВИТЬ В TELEGRAM' : 'ПОДЕЛИТЬСЯ', 'btn btn-primary', () => {
    void sendShare(summary);
  });
  send.dataset.shareSend = '1';
  act.append(
    send,
    btn('КОПИРОВАТЬ ССЫЛКУ', 'btn btn-ghost', () => {
      void copyText(`${shareTextSafe(summary)} ${url}`).then((ok) => {
        linkP.textContent = ok ? 'Ссылка скопирована!' : url;
      });
    }),
    btn('ЗАКРЫТЬ', 'btn btn-ghost', () => closeHub()),
  );
  body.append(act);
}

export function shareTextSafe(s: RaceSummary): string {
  return `VELOCITY X: ${s.mapName} — ${s.time.toFixed(2)} с, ${s.place} место. Побей мой заезд!`;
}

function showOnboarding() {
  window.dispatchEvent(new CustomEvent('virazh:onboarding'));
}

export function initHub(a: HubActions) {
  actions = a;
  const map: [HTMLElement | null, HubKind][] = [
    [el.btnDaily, 'daily'],
    [el.btnWeekly, 'weekly'],
    [el.btnEvents, 'events'],
    [el.btnSeason, 'season'],
    [el.btnShop, 'shop'],
    [el.btnCommunity, 'community'],
    [el.btnSettings, 'settings'],
  ];
  for (const [node, kind] of map) {
    node?.addEventListener('click', () => {
      uiCue('click');
      openHub(kind);
    });
  }
  el.hubClose.addEventListener('click', () => {
    uiCue('click');
    closeHub();
  });
  el.hub.addEventListener('pointerdown', (e) => {
    if (e.target === el.hub) closeHub();
  });
  el.hub.addEventListener('keydown', (e) => {
    if (e.key !== 'Tab') return;
    const focusables = [...el.hub.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), summary, a[href]')].filter((n) => n.getClientRects().length > 0);
    if (!focusables.length) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    const active = document.activeElement as HTMLElement | null;
    if (e.shiftKey && (!active || !el.hub.contains(active) || active === first)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && (!active || !el.hub.contains(active) || active === last)) {
      e.preventDefault();
      first.focus();
    }
  });
  window.addEventListener('virazh:open-shop', () => openHub('shop'));
  window.addEventListener('virazh:owned-changed', () => {
    if (state.hubOpen && currentKind === 'shop') openHub('shop');
  });
  refreshDailyChip();
}

export function refreshDailyChip() {
  if (!el.btnDaily || !el.dailyChipSub) return;
  const st = dailyState();
  const seed = dailySeed();
  const info = trackLabel(seed);
  const target = dailyTarget(info.length);
  el.dailyChipSub.textContent = st.done ? (st.targetBeaten ? `✓ ${fmtTime(st.best)}` : `ЛУЧШЕЕ ${fmtTime(st.best)}`) : `ЦЕЛЬ ${fmtTime(target)}`;
  el.btnDaily.classList.toggle('done', st.done && st.targetBeaten);
}

const BIOME_RU: Record<string, string> = {
  'sunset-coast': 'закатное побережье', 'neon-city': 'неоновый город', 'ice-pass': 'ледяной перевал',
  'coral-reef': 'коралловый риф', 'obsidian-dunes': 'обсидиановые дюны', 'storm-cape': 'грозовой мыс',
  'amethyst-wastes': 'аметистовые пустоши', 'ceres-harbor': 'гавань Цереры', 'silicon-hills': 'кремниевые сопки',
  'emerald-rift': 'изумрудный разлом', 'polar-storm': 'полярный шторм', 'alps': 'Альпы',
  'barcelona': 'Барселона', 'great-wall': 'Великая стена', 'dubai': 'Дубай', 'guiana': 'Гвиана',
  'iceland': 'Исландия', 'london': 'Лондон', 'monaco': 'Монако', 'nevada': 'Невада',
  'san-diego': 'Сан-Диего', 'venice': 'Венеция', 'tokyo': 'Токио', 'monza-park': 'парк Монцы',
  'ardennes': 'Арденны', 'brazil-plateau': 'Бразильское плато', 'styria': 'Штирия', 'north-sea-dunes': 'дюны Северного моря',
};
const TITLES: Record<HubKind, [string, string]> = {
  daily: ['ТРАССА ДНЯ', 'НОВЫЙ СИД КАЖДЫЙ ДЕНЬ'],
  weekly: ['ТУРНИР НЕДЕЛИ', 'КАРТА НЕДЕЛИ · ТОП-100'],
  events: ['СОБЫТИЯ', 'ОСОБЫЕ РЕЖИМЫ · НАГРАДЫ РАЗ В ДЕНЬ'],
  season: ['СЕЗОН И МИССИИ', 'БЕСПЛАТНЫЙ КОСМЕТИЧЕСКИЙ ПРОПУСК'],
  shop: ['МАГАЗИН', 'ТОЛЬКО КОСМЕТИКА'],
  community: ['СООБЩЕСТВО', 'ТРАССЫ ПО СИДУ · ВЫЗОВЫ · ПОВТОРЫ'],
  settings: ['НАСТРОЙКИ', 'ГРАФИКА · ДОСТУПНОСТЬ'],
  share: ['ПОДЕЛИТЬСЯ ЗАЕЗДОМ', 'КАРТОЧКА И ВЫЗОВ'],
};

export function openHub(kind: HubKind, summary?: RaceSummary) {
  if (kind === 'share' && summary) currentSummary = summary;
  if (kind !== 'share' && state.ui !== 'menu') return;
  if (kind === 'share' && state.ui !== 'finish' && state.ui !== 'menu') return;
  currentKind = kind;
  el.hubKicker.textContent = TITLES[kind][1];
  el.hubTitle.textContent = TITLES[kind][0];
  el.hubBody.textContent = '';
  el.hubBody.scrollTop = 0;
  if (kind === 'daily') renderDaily(el.hubBody);
  else if (kind === 'weekly') renderWeekly(el.hubBody);
  else if (kind === 'events') renderEvents(el.hubBody);
  else if (kind === 'season') renderSeason(el.hubBody);
  else if (kind === 'shop') renderShop(el.hubBody);
  else if (kind === 'community') renderCommunity(el.hubBody);
  else if (kind === 'settings') renderSettings(el.hubBody);
  else if (kind === 'share' && currentSummary) renderShare(el.hubBody, currentSummary);
  if (!state.hubOpen) {
    hubReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    state.hubOpen = true;
    syncBackButton();
  }
  show(el.hub);
  (el.hub.querySelector<HTMLElement>('button:not([disabled])') ?? el.hubClose).focus();
}

export function closeHub(restoreFocus = true) {
  if (!state.hubOpen) return;
  currentKind = null;
  state.hubOpen = false;
  hide(el.hub);
  syncBackButton();
  if (restoreFocus) (hubReturnFocus ?? el.btnShop)?.focus();
  hubReturnFocus = null;
}

export function hubSummary(): RaceSummary | null {
  return currentSummary;
}

async function shareNextStep(text: string, url: string): Promise<'tg' | 'share' | 'copy'> {
  const wa = tg as unknown as { openTelegramLink?: (u: string) => void } | undefined;
  if (inTelegram && wa?.openTelegramLink) {
    wa.openTelegramLink(telegramShareUrl(text, url));
    return 'tg';
  }
  if (typeof navigator.share === 'function') {
    try {
      await navigator.share({ title: 'VELOCITY X: NITRO RUSH', text, url });
      return 'share';
    } catch {
      /* user cancelled or unsupported */
    }
  }
  await copyText(`${text} ${url}`);
  return 'copy';
}

export async function sendShare(summary: RaceSummary) {
  const url = shareLandingUrl(summary.challengeCode);
  trackMetric('shares');
  await shareNextStep(shareTextSafe(summary), url);
}

export async function shareInvite(seed: number, text: string) {
  const url = shareLandingUrl(seedInvite(seed));
  trackMetric('shares');
  await shareNextStep(text, url);
}
