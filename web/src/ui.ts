// Screens, race flow, HUD and event presentation.

import {
  wasmEliminationTick,
  wasmFinishNow,
  wasmPause,
  wasmResume,
  wasmSetDifficulty,
  wasmSetGhost,
  wasmSetLaps,
  wasmStartRace,
  wasmToMenu,
  type GameEvent,
  type Hud,
} from './api';
import { uiCue } from './audio';
import { $, el, fmtTime, hide, isTouch, setText, show, toggle } from './dom';
import { closeHub, openHub, refreshDailyChip } from './hub';
import { clearInputs, prepareTilt } from './input';
import { applyMap, closeGarage, closeMaps, getCurrentMapId, mapInfo, renderBest, selectedCarBrief, syncBackButton, syncMenuUi } from './menu';
import { BASE_LABELS, BASE_STARS, claimStarRewards, driverStars } from './progression';
import { DIFFICULTY_RUST, ELIM_FIRST, ELIM_TICK, elimTicksDue, eventById, finishRun, mapScope, prepareRaceGhost, readSettings, seedInfo, trackMetric, writeSettings, type RaceSummary } from './meta';
import { drawMinimap, syncMinimapSize } from './minimap';
import { submitRun } from './online';
import { state, type Ui } from './state';
import { addCoins, readBest, starsForPlace, writeBest } from './storage';

export function setUi(next: Ui) {
  if (next !== 'menu') {
    if (state.mapsOpen) closeMaps(false);
    if (state.garageOpen) closeGarage(false);
    if (state.hubOpen && next !== 'finish') closeHub(false);
    if (state.onboarding) hideOnboarding();
    if (state.photo) exitPhoto(false);
  }
  state.ui = next;
  hide(el.menu);
  hide(el.pause);
  hide(el.finish);
  hide(el.hud);
  hide(el.touch);
  hide(el.racePlayer);
  el.tint.style.opacity = '0';
  if (next === 'menu') {
    renderBest();
    syncMenuUi();
    refreshDailyChip();
    show(el.menu);
  } else if (next === 'race' || next === 'paused' || next === 'finish') {
    show(el.hud);
    syncMinimapSize();
    if (next === 'race') {
      show(el.racePlayer);
      if (isTouch) show(el.touch);
    }
    if (next === 'paused') show(el.pause);
    if (next === 'finish') show(el.finish);
  }
  if (next === 'paused') $('#btn-resume').focus();
  else if (next === 'finish') $('#btn-again').focus();
  syncBackButton();
}

function trapFocus(root: HTMLElement) {
  root.addEventListener('keydown', (e) => {
    if (e.key !== 'Tab') return;
    const f = [...root.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), a[href]')].filter((n) => n.getClientRects().length > 0);
    if (!f.length) return;
    const first = f[0];
    const last = f[f.length - 1];
    const inside = root.contains(document.activeElement);
    if (e.shiftKey && (!inside || document.activeElement === first)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && (!inside || document.activeElement === last)) {
      e.preventDefault();
      first.focus();
    }
  });
}
trapFocus(el.pause);
trapFocus(el.finish);
trapFocus(el.onboarding);

// ---------- onboarding / tutorial / photo ----------
let tutorialT = 0;
export function showOnboarding() {
  if (state.ui !== 'menu') return;
  state.onboarding = true;
  show(el.onboarding);
  syncBackButton();
  el.onbStart.focus();
}
export function hideOnboarding() {
  state.onboarding = false;
  hide(el.onboarding);
  syncBackButton();
  try {
    localStorage.setItem('virazh3d.onboard', '1');
  } catch {
    /* ignore */
  }
}
export function onboardingDone() {
  return localStorage.getItem('virazh3d.onboard') === '1';
}
function tutorialSeen() {
  try {
    return localStorage.getItem('virazh3d.tutorial') === '1';
  } catch {
    return true;
  }
}
function markTutorialSeen() {
  clearTimeout(tutorialT);
  hide(el.hudTutorial);
  try {
    localStorage.setItem('virazh3d.tutorial', '1');
  } catch {
    /* ignore */
  }
}
function maybeShowTutorial() {
  clearTimeout(tutorialT);
  if (tutorialSeen() || state.raceMode !== 'sprint') {
    hide(el.hudTutorial);
    return;
  }
  el.hudTutorial.textContent = isTouch ? 'ТАП ТОРМОЗА В ПОВОРОТЕ — ДРИФТ' : 'ТОРМОЗ В ПОВОРОТЕ — ДРИФТ';
  const sub = document.createElement('span');
  sub.textContent = isTouch ? 'ДЕРЖИ РУЛЬ И СВАЙПНИ НИТРО НА ПРЯМОЙ' : 'ПРОБЕЛ — НИТРО ×3 НА 70%+';
  el.hudTutorial.append(sub);
  show(el.hudTutorial);
  tutorialT = window.setTimeout(() => hide(el.hudTutorial), 9500);
}

export function togglePhoto() {
  if (state.ui !== 'race' && state.ui !== 'paused') return;
  if (state.photo) exitPhoto(true);
  else {
    state.photo = true;
    if (state.ui === 'race') {
      wasmPause();
      clearInputs();
    }
    hide(el.pause);
    hide(el.racePlayer);
    document.body.classList.add('photo');
    show(el.photoBar);
    uiCue('click');
  }
}
export function exitPhoto(resume: boolean) {
  if (!state.photo) return;
  state.photo = false;
  document.body.classList.remove('photo');
  hide(el.photoBar);
  if (state.ui === 'race' && resume) show(el.racePlayer);
  if (resume && state.ui === 'race') wasmResume();
  else if (resume && state.ui === 'paused') show(el.pause);
}

let countdownHideT = 0;
let toastT = 0;
let finishT = 0;
let flashT = 0;

function showCountdown(text: string, go = false) {
  const c = el.countdown;
  c.textContent = text;
  c.classList.remove('hidden');
  c.classList.toggle('go', go);
  c.classList.remove('pop');
  void c.offsetWidth;
  c.classList.add('pop');
  clearTimeout(countdownHideT);
  countdownHideT = window.setTimeout(() => hide(c), go ? 750 : 920);
}

function showToast(text: string, cls = '', ms = 1100) {
  const t = el.toast;
  t.textContent = text;
  t.className = 'toast on ' + cls;
  clearTimeout(toastT);
  toastT = window.setTimeout(() => {
    t.classList.remove('on');
  }, ms);
}

function flash(cls: 'go' | 'crash' | 'gold') {
  el.flash.className = '';
  void el.flash.offsetWidth;
  el.flash.className = cls;
  clearTimeout(flashT);
  flashT = window.setTimeout(() => {
    el.flash.className = '';
  }, 620);
}

let splitTimes: number[] = [];
let splitT = 0;

export const getSplitTimes = () => [...splitTimes];

let lastSummary: RaceSummary | null = null;
export const getLastSummary = () => lastSummary;

export function startRace() {
  clearTimeout(finishT);
  clearTimeout(splitT);
  splitTimes = [];
  el.split.classList.add('hidden');
  el.split.classList.remove('show');
  el.split.textContent = '';
  clearInputs();
  hide(el.countdown);
  hide(el.wreck);
  hide(el.wrongWay);
  document.body.classList.remove('wrong-way');
  el.toast.classList.remove('on');
  el.flash.className = '';
  el.finishRecord.classList.add('hidden');
  el.finishExtra.classList.add('hidden');
  el.finishExtra.textContent = '';
  el.hudGhost.classList.add('hidden');
  el.hud.classList.remove('scrape', 'nitro-on');
  uiCue('confirm');
  void prepareTilt();
  elimTicks = 0;
  trackMetric('races');
  if (state.raceMode === 'daily') trackMetric('dailyRuns');
  if (state.raceMode === 'weekly') trackMetric('weeklyRuns');
  // Lap count: player setting for free races, always 1 for daily/weekly/challenge/events.
  const laps = state.raceMode === 'sprint' || state.raceMode === 'seed' ? readSettings().laps : 1;
  state.raceLaps = laps;
  wasmSetLaps(laps);
  wasmSetDifficulty(DIFFICULTY_RUST[readSettings().difficulty]);
  // Ghost preview: stored best / challenge target / synthetic pace ghost (single-lap only).
  const preview = prepareRaceGhost();
  const ghost = laps > 1 ? [] : preview;
  const flat = new Float32Array(ghost.length * 4);
  ghost.forEach((p, i) => {
    flat[i * 4] = p[0];
    flat[i * 4 + 1] = p[1];
    flat[i * 4 + 2] = p[2];
    flat[i * 4 + 3] = p[3];
  });
  wasmSetGhost(flat);
  setUi('race');
  wasmStartRace();
  const modeLabel =
    state.raceMode === 'daily'
      ? 'ТРАССА ДНЯ'
      : state.raceMode === 'weekly'
        ? 'ТУРНИР НЕДЕЛИ'
        : state.raceMode === 'challenge' && state.challenge
          ? `ВЫЗОВ · ЦЕЛЬ ${fmtTime(state.challenge.time)}`
          : state.raceMode === 'seed'
            ? `ТРАССА #${state.raceSeed}`
            : state.raceMode === 'event' && state.raceEvent
              ? (eventHudLabel({ time: 0 }) ?? '')
              : '';
  if (modeLabel) {
    el.hudMode.textContent = modeLabel;
    show(el.hudMode);
  } else hide(el.hudMode);
  maybeShowTutorial();
}

export function toMenu() {
  clearTimeout(finishT);
  if (state.photo) exitPhoto(false);
  clearTimeout(tutorialT);
  hide(el.hudTutorial);
  clearInputs();
  uiCue('click');
  state.raceMode = 'sprint';
  state.raceEvent = null;
  state.challenge = null;
  state.raceScope = mapScope(getCurrentMapId());
  state.raceSeed = null;
  state.raceLaps = 1;
  wasmToMenu();
  applyMap(getCurrentMapId());
  setUi('menu');
  refreshDailyChip();
}

export function pauseRace() {
  if (state.ui !== 'race' || state.photo) return;
  wasmPause();
  clearInputs();
  uiCue('pause');
  setUi('paused');
}

export function resumeRace() {
  if (state.ui !== 'paused') return;
  wasmResume();
  void prepareTilt();
  uiCue('play');
  setUi('race');
}

export function handleEscape() {
  if (state.photo) exitPhoto(true);
  else if (state.hubOpen) closeHub();
  else if (state.mapsOpen) closeMaps();
  else if (state.garageOpen) closeGarage();
  else if (state.onboarding) hideOnboarding();
  else if (state.ui === 'race') pauseRace();
  else if (state.ui === 'paused') resumeRace();
  else if (state.ui === 'finish') toMenu();
}

$('#btn-start').addEventListener('click', startRace);
$('#btn-pause').addEventListener('click', pauseRace);
$('#btn-resume').addEventListener('click', resumeRace);
$('#btn-restart').addEventListener('click', startRace);
$('#btn-to-menu').addEventListener('click', toMenu);
$('#btn-again').addEventListener('click', startRace);
$('#btn-finish-menu').addEventListener('click', toMenu);
$('#btn-share').addEventListener('click', () => {
  if (lastSummary) openHub('share', lastSummary);
});
el.btnPhoto.addEventListener('click', () => togglePhoto());
$('#photo-exit').addEventListener('click', () => exitPhoto(true));
el.onbStart.addEventListener('click', () => {
  hideOnboarding();
  startRace();
});
el.onbMenu.addEventListener('click', () => {
  uiCue('click');
  hideOnboarding();
});
el.btnReduceShake.addEventListener('click', () => {
  const s = readSettings();
  writeSettings({ ...s, reduceShake: !s.reduceShake });
  syncFxButtons();
  window.dispatchEvent(new CustomEvent('virazh:settings'));
});
el.btnReduceFlash.addEventListener('click', () => {
  const s = readSettings();
  writeSettings({ ...s, reduceFlash: !s.reduceFlash });
  syncFxButtons();
  window.dispatchEvent(new CustomEvent('virazh:settings'));
});
export function syncFxButtons() {
  const s = readSettings();
  for (const [node, on] of [
    [el.btnReduceShake, s.reduceShake],
    [el.btnReduceFlash, s.reduceFlash],
  ] as const) {
    node.classList.toggle('off', !on);
    node.classList.toggle('on', on);
    node.textContent = on ? 'ВКЛ' : 'ВЫКЛ';
    node.setAttribute('aria-pressed', String(on));
  }
}
syncFxButtons();

document.addEventListener('visibilitychange', () => {
  if (document.hidden && state.ui === 'race') pauseRace();
});

// ---------- HUD ----------
let lastCoins = 0;
let lastHud: Hud = { scene: 'menu' };

export const getLastHud = () => lastHud;

// ---------- daily events: HUD label + tick driver ----------
let elimTicks = 0;

function eventHudLabel(hud: Partial<Hud>): string | null {
  const ev = eventById(state.raceEvent);
  if (!ev) return null;
  const t = hud.time ?? 0;
  if (ev.id === 'knockout') {
    const left = Math.max(0, ev.limit - t);
    return `НОКАУТ ${Math.min(ev.need, hud.takedowns ?? 0)}/${ev.need} · ${fmtTime(left)}`;
  }
  if (ev.id === 'drift') {
    const left = Math.max(0, ev.limit - t);
    return `ДРИФТ ${Math.min(ev.need, hud.driftTotal ?? 0).toFixed(1)}/${ev.need.toFixed(1)} С · ${fmtTime(left)}`;
  }
  const done = hud.elimAi ?? 0;
  if (done >= ev.need || hud.playerOut) return `ВЫЖИВАНИЕ ${done}/${ev.need} · ${hud.playerOut ? 'ВЫБЫЛ' : 'ПОБЕДА'}`;
  const next = ELIM_FIRST + done * ELIM_TICK;
  return `ВЫЖИВАНИЕ ${done}/${ev.need} · ВЫБЫВАНИЕ ${fmtTime(Math.max(0, next - t))}`;
}

/** Drives event rules between sim steps. Returns true when a wasm call may have emitted events. */
export function tickRaceEvent(hud: Hud): boolean {
  if (state.raceMode !== 'event' || !state.raceEvent || state.photo) return false;
  if (hud.phase !== 'racing') return false;
  const ev = eventById(state.raceEvent);
  if (!ev) return false;
  const t = hud.time ?? 0;
  if (ev.limit > 0 && t >= ev.limit) {
    wasmFinishNow();
    return true;
  }
  if (ev.id === 'elim') {
    const due = elimTicksDue(t, ev.need);
    if (due > elimTicks) {
      elimTicks = due;
      const res = wasmEliminationTick();
      if (res === 0) showToast(`СОПЕРНИК ВЫБЫЛ · ОСТАЛОСЬ ${ev.need - elimTicks + 1}`, 'pink', 1600);
      else if (res === 1) showToast('ТЫ ВЫБЫЛ', 'crash', 1600);
      else if (res === 2) showToast('ПОСЛЕДНИЙ СОПЕРНИК ВЫБЫЛ!', 'gold', 1600);
      return res !== 3;
    }
  }
  return false;
}

export function updateHud(hud: Hud) {
  if (hud.scene !== 'race' || state.ui === 'menu') return;
  lastHud = hud;
  setText(el.speed, String(Math.round(hud.speed ?? 0)));
  const nitro = hud.nitro ?? 0;
  const active = !!hud.nitroActive;
  const perfect = !!hud.nitroPerfect;
  const stage = active ? Math.max(1, Math.min(3, hud.nitroStage ?? 1)) : 0;
  el.nitroFill.style.width = `${(nitro * 100).toFixed(1)}%`;
  toggle(el.nitroBar, 'ready', nitro >= 0.7 && !active);
  toggle(el.nitroBar, 'active', active);
  toggle(el.nitroBar, 'perfect', active && perfect);
  toggle(el.nitroWrap, 'active', active);
  el.nitroBar.dataset.stage = String(stage);
  el.hud.classList.toggle('nitro-on', active);
  setText(
    el.nitroHint,
    active
      ? `${perfect ? 'ИДЕАЛЬНО' : 'АКТИВНО'}${stage > 1 ? ` ×${stage}` : ''}`
      : nitro >= 0.7
        ? 'ГОТОВ · ЖМИ'
        : 'НИТРО 70%+',
  );
  el.nitroBar.setAttribute('aria-valuenow', String(Math.round(nitro * 100)));

  const place = hud.place ?? 1;
  setText(el.place, String(place));
  toggle(el.placeBox, 'first', place === 1);
  const lap = Math.max(1, hud.lap ?? 1);
  const laps = Math.max(lap, hud.laps ?? 1);
  setText(el.lapCur, String(lap));
  setText(el.lapTotal, String(laps));
  setText(el.lapWord, lapWord(laps));
  const prog = Math.max(0, Math.min(1, hud.progress ?? 0));
  el.progressFill.style.width = `${(prog * 100).toFixed(2)}%`;
  el.progressDot.style.left = `${(prog * 100).toFixed(2)}%`;
  setText(el.time, fmtTime(hud.time ?? 0));
  const coins = hud.coins ?? 0;
  setText(el.coins, String(coins));
  if (coins > lastCoins) {
    el.coinsBox.classList.remove('bump');
    void el.coinsBox.offsetWidth;
    el.coinsBox.classList.add('bump');
  }
  lastCoins = coins;

  toggle(el.tagDrift, 'on', !!hud.drift);
  toggle(el.tagNitro, 'on', active);
  toggle(el.tagNitro, 'perfect', active && perfect);
  setText(
    el.tagNitro,
    active ? `${perfect ? 'ИДЕАЛЬНЫЙ НИТРО' : 'НИТРО'}${stage > 1 ? ` ×${stage}` : ''}` : 'НИТРО',
  );
  el.tint.style.opacity = active ? (perfect ? '1' : '0.55') : '0';
  toggle(el.wreck, 'hidden', !hud.wreck);
  toggle(el.wrongWay, 'hidden', !hud.wrongWay);
  document.body.classList.toggle('wrong-way', !!hud.wrongWay);
  if (hud.wrongWay) {
    setText(el.wrongWayTimer, `ВОЗВРАТ НА ТРАССУ ЧЕРЕЗ ${Math.ceil(Math.max(0, hud.wrongIn ?? 0))} С`);
  }
  // Ghost delta chip
  if (hud.hasGhost && typeof hud.ghostDelta === 'number') {
    show(el.hudGhost);
    const d = hud.ghostDelta;
    toggle(el.hudGhost, 'ahead', d <= 0);
    toggle(el.hudGhost, 'behind', d > 0);
    setText(el.hudGhostDelta, `${d <= 0 ? '−' : '+'}${Math.abs(d).toFixed(2)}`);
  } else hide(el.hudGhost);
  toggle(el.hud, 'scrape', !!hud.scrape && (hud.scrape ? true : false));
  if (hud.drift && !tutorialSeen()) markTutorialSeen();
  const dmg = Math.max(0, Math.min(100, hud.damage ?? 0));
  el.damageFill.style.width = `${dmg.toFixed(1)}%`;
  setText(el.damageVal, `${Math.round(dmg)}%`);
  el.damageBox.setAttribute('aria-valuenow', String(Math.round(dmg)));
  el.damageBox.classList.toggle('high', dmg >= 70);
  el.damageBox.classList.toggle('danger', dmg >= 100);
  if (state.raceMode === 'event' && state.raceEvent) {
    const label = eventHudLabel(hud);
    if (label) {
      setText(el.hudMode, label);
      show(el.hudMode);
    }
  }
  drawMinimap(hud);
}

export function handleEvent(ev: GameEvent, hud: Hud) {
  switch (ev.k) {
    case 'countdown':
      showCountdown(String(Math.round(ev.v)));
      break;
    case 'go':
      showCountdown('GO!', true);
      flash('go');
      break;
    case 'coin':
      break;
    case 'near_miss':
      showToast('ПРОЛЁТ +НИТРО', 'pink', 900);
      break;
    case 'sector':
      showSplit(ev.v);
      break;
    case 'lap':
      showToast(`КРУГ ${Math.round(ev.v)}/${hud.laps ?? state.raceLaps}`, 'gold', 1300);
      flash('go');
      break;
    case 'nitro_start': {
      const stage = Math.round(ev.v);
      showToast(stage > 1 ? `НИТРО ×${stage}!` : 'НИТРО!', 'pink', 900);
      break;
    }
    case 'nitro_perfect':
      showToast('ИДЕАЛЬНЫЙ НИТРО!', 'gold', 1300);
      flash('gold');
      break;
    case 'takedown':
      showToast('СБИЛ! +НИТРО', 'gold', 1100);
      break;
    case 'knockout':
      showToast('НОКАУТ! +НИТРО', 'gold', 1400);
      flash('gold');
      break;
    case 'smash':
      showToast('СНЁС ПРЕПЯТСТВИЕ +НИТРО', 'pink', 900);
      break;
    case 'scrape':
      break;
    case 'crash':
      flash('crash');
      if (ev.v > 0) showToast(`АВАРИЯ ${Math.round(ev.v)}%`, 'pink', 800);
      break;
    case 'wrong_way':
      showToast('НЕ ТУДА!', 'pink', 1400);
      uiCue('deny');
      break;
    case 'respawn':
      if (ev.v >= 0.5) {
        hide(el.wrongWay);
        showToast('НА ТРАССУ!', 'gold', 1200);
      }
      break;
    case 'finish':
      hide(el.wrongWay);
      onFinish(hud);
      break;
  }
}

function showSplit(t: number) {
  const idx = splitTimes.length;
  if (idx >= 2) return;
  splitTimes.push(t);
  const prev = readBest(getCurrentMapId())?.splits?.[idx];
  const delta = typeof prev === 'number' ? t - prev : null;
  const deltaTxt =
    delta === null
      ? ''
      : ` <b class="${delta <= 0 ? 'neg' : 'pos'}">${delta <= 0 ? '−' : '+'}${Math.abs(delta).toFixed(2)}</b>`;
  el.split.innerHTML = `СЕКТОР ${idx + 1} · ${fmtTime(t)}${deltaTxt}`;
  el.split.classList.remove('hidden', 'show');
  void el.split.offsetWidth;
  el.split.classList.add('show');
  clearTimeout(splitT);
  splitT = window.setTimeout(() => {
    el.split.classList.remove('show');
    el.split.classList.add('hidden');
  }, 2300);
}

const PLACE_BONUS = [0, 1000, 650, 350, 200];

function lapWord(n: number): string {
  const m10 = n % 10;
  const m100 = n % 100;
  if (m10 === 1 && m100 !== 11) return 'КРУГ';
  if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return 'КРУГА';
  return 'КРУГОВ';
}

function mapNameNow(): string {
  if (state.raceMode === 'daily' || state.raceMode === 'weekly') {
    const seed = state.raceSeed ?? 0;
    return seedInfo(seed)?.name ?? `Трасса #${seed}`;
  }
  if (state.raceMode === 'challenge') return state.challenge ? `Вызов · ${mapInfo(state.challenge.map)?.name ?? (state.challenge.seed !== null ? `Трасса #${state.challenge.seed}` : 'Трасса')}` : 'Вызов';
  if (state.raceSeed !== null) return seedInfo(state.raceSeed)?.name ?? `Трасса #${state.raceSeed}`;
  return mapInfo(getCurrentMapId())?.name ?? 'Трасса';
}

function onFinish(hud: Hud) {
  const place = hud.finishPlace || hud.place || 1;
  const baseCoins = (hud.coins ?? 0) * 10 + (PLACE_BONUS[place] ?? 200) + (hud.nearMisses ?? 0) * 25;
  const time = hud.finishTime || hud.time || 0;
  const brief = selectedCarBrief();
  let summary: RaceSummary;
  try {
    summary = finishRun({
      place,
      time,
      coinsBase: baseCoins,
      mapName: mapNameNow(),
      drift: hud.driftTotal ?? 0,
      driftBest: hud.driftBest ?? 0,
      takedowns: hud.takedowns ?? 0,
      perfectNitros: hud.perfectNitros ?? 0,
      nearMisses: hud.nearMisses ?? 0,
      eliminated: hud.elimAi ?? 0,
      playerOut: !!hud.playerOut,
      car: brief.id,
      pr: brief.pr,
    });
  } catch (e) {
    console.warn('finish meta failed:', e);
    summary = {
      scope: state.raceScope, mode: state.raceMode, mapName: mapNameNow(), place, time, coins: baseCoins,
      drift: hud.driftTotal ?? 0, driftBest: hud.driftBest ?? 0, takedowns: hud.takedowns ?? 0,
      perfectNitros: hud.perfectNitros ?? 0, nearMisses: hud.nearMisses ?? 0, record: false,
      targetBeaten: false, target: null, challengeCode: null, boardRank: null, missionsDone: [], passXp: 0,
      eventDone: false, eventTitle: null, eventReward: 0, eventXp: 0, starBonus: 0, car: brief.id, pr: brief.pr,
    };
  }
  lastSummary = summary;
  if (summary.time > 0) {
    void submitRun({
      scope: summary.scope,
      time: summary.time,
      place: summary.place,
      mode: summary.mode,
      seed: state.raceSeed,
      code: summary.challengeCode,
      car: brief.id,
      pr: brief.pr,
    });
  }
  clearTimeout(finishT);
  finishT = window.setTimeout(() => {
    if (state.ui !== 'race') return;
    showFinish({
      place,
      time,
      coins: summary.coins,
      miss: hud.nearMisses ?? 0,
      knockouts: hud.knockouts ?? 0,
      smashes: hud.smashes ?? 0,
      summary,
    });
  }, 1100);
}

function showFinish(data: { place: number; time: number; coins: number; miss: number; knockouts: number; smashes: number; summary: RaceSummary }) {
  const summary = data.summary;
  setText(el.finishPlace, String(data.place));
  const stars = starsForPlace(data.place);
  if (el.finishStars) {
    el.finishStars.innerHTML = [0, 1, 2].map((i) => `<i${i < stars ? ' class="on"' : ''}>★</i>`).join('');
    el.finishStars.setAttribute('aria-label', `Звёзды за заезд: ${stars} из 3`);
  }
  setText(el.finishTime, fmtTime(data.time));
  setText(el.finishMiss, String(data.miss));
  const prevStars = driverStars();
  const mapId = getCurrentMapId();
  let isRecord = summary.record;
  if (state.raceMode === 'sprint' && state.raceLaps === 1) {
    const best = readBest(mapId);
    isRecord = !best || data.time < best.time;
    if (isRecord) {
      const splits = splitTimes.length ? [...splitTimes, data.time] : [];
      // Keep the best podium ever achieved on this map alongside the fastest time.
      const place = best && starsForPlace(best.place) > starsForPlace(data.place) ? best.place : data.place;
      writeBest(mapId, { time: data.time, place, splits });
    }
  }
  const newStars = driverStars();
  const rewards = claimStarRewards(newStars);
  const totalCoins = data.coins + rewards.coins;
  summary.coins = totalCoins;
  setText(el.finishCoins, totalCoins.toLocaleString('ru-RU'));
  if (summary.mode === 'event' && summary.eventTitle) {
    toggle(el.finishRecord, 'hidden', false);
    el.finishRecord.textContent = summary.eventDone ? `${summary.eventTitle}: ВЫПОЛНЕНО!` : `${summary.eventTitle}: ПРОВАЛЕНО`;
  } else {
    toggle(el.finishRecord, 'hidden', !isRecord);
    if (isRecord) el.finishRecord.textContent = summary.mode === 'daily' && summary.targetBeaten ? 'ЦЕЛЬ ДНЯ ВЗЯТА!' : 'НОВЫЙ РЕКОРД!';
  }
  // Extras: drift, takedowns, perfect nitro, target, pass XP, missions.
  el.finishExtra.textContent = '';
  el.finishExtra.classList.remove('hidden');
  const chip = (label: string, good = false) => {
    const c = document.createElement('span');
    c.className = 'fe-chip' + (good ? ' good' : '');
    c.textContent = label;
    el.finishExtra.append(c);
  };
  if (state.raceLaps > 1) chip(`ДИСТАНЦИЯ: ${state.raceLaps} ${lapWord(state.raceLaps)}`, true);
  if (summary.target !== null) chip(`ЦЕЛЬ ${fmtTime(summary.target)} ${summary.targetBeaten ? '— ВЗЯТА' : '— НЕ ВЗЯТА'}`, summary.targetBeaten);
  if (summary.eventTitle) chip(`СОБЫТИЕ: ${summary.eventDone ? 'ВЫПОЛНЕНО' : 'ПРОВАЛЕНО'}`, summary.eventDone);
  if (summary.eventReward > 0) chip(`+${summary.eventReward} МОНЕТ ЗА СОБЫТИЕ`, true);
  if (summary.eventXp > 0) chip(`+${summary.eventXp} ОПЫТА ЗА СОБЫТИЕ`, true);
  if (summary.starBonus > 0) chip(`+${summary.starBonus} МОНЕТ ЗА ЗВЁЗДЫ`, true);
  if (rewards.coins > 0) chip(`+${rewards.coins} МОНЕТ ЗА ${rewards.tiers.map((t) => `${t}★`).join(' ')}`, true);
  for (const [id, need] of Object.entries(BASE_STARS)) {
    if (need > 0 && prevStars < need && newStars >= need) chip(`ОТКРЫТА КОЛЛЕКЦИЯ: ${BASE_LABELS[id] ?? id}`, true);
  }
  if (summary.drift > 0) chip(`ДРИФТ ${summary.drift.toFixed(1)} С`);
  if (summary.takedowns > 0) chip(`СБИЛ ${summary.takedowns}`);
  if (data.knockouts > 0) chip(`НОКАУТОВ ${data.knockouts}`, true);
  if (data.smashes > 0) chip(`СНЕСЕНО ПРЕПЯТСТВИЙ ${data.smashes}`);
  if (summary.perfectNitros > 0) chip(`ИДЕАЛЬНО ×${summary.perfectNitros}`);
  if (summary.passXp > 0) chip(`+${summary.passXp} ОПЫТА ПРОПУСКА`);
  if (summary.missionsDone.length) chip(`МИССИИ: ${summary.missionsDone.length} — ЗАБРАТЬ В СЕЗОНЕ`, true);
  if (summary.boardRank) chip(`МЕСТО В ЛЕНТЕ #${summary.boardRank}`);
  addCoins(data.coins);
  clearInputs();
  setUi('finish');
}
