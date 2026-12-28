// Screens, race flow, HUD and event presentation.

import {
  wasmPause,
  wasmResume,
  wasmStartRace,
  wasmToMenu,
  type GameEvent,
  type Hud,
} from './api';
import { uiCue } from './audio';
import { $, el, fmtTime, hide, isTouch, setText, show, toggle } from './dom';
import { clearInputs, prepareTilt } from './input';
import { closeGarage, closeMaps, getCurrentMapId, renderBest, syncBackButton, syncMenuUi } from './menu';
import { drawMinimap, syncMinimapSize } from './minimap';
import { state, type Ui } from './state';
import { addCoins, readBest, starsForPlace, writeBest } from './storage';

export function setUi(next: Ui) {
  if (next !== 'menu' && state.mapsOpen) closeMaps(false);
  if (next !== 'menu' && state.garageOpen) closeGarage(false);
  state.ui = next;
  hide(el.menu);
  hide(el.pause);
  hide(el.finish);
  hide(el.hud);
  hide(el.touch);
  el.tint.style.opacity = '0';
  if (next === 'menu') {
    renderBest();
    syncMenuUi();
    show(el.menu);
  } else if (next === 'race' || next === 'paused' || next === 'finish') {
    show(el.hud);
    syncMinimapSize();
    if (next === 'race' && isTouch) show(el.touch);
    if (next === 'paused') show(el.pause);
    if (next === 'finish') show(el.finish);
  }
  syncBackButton();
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
  el.toast.classList.remove('on');
  el.flash.className = '';
  el.finishRecord.classList.add('hidden');
  uiCue('confirm');
  void prepareTilt();
  setUi('race');
  wasmStartRace();
}

export function toMenu() {
  clearTimeout(finishT);
  clearInputs();
  uiCue('click');
  wasmToMenu();
  setUi('menu');
}

export function pauseRace() {
  if (state.ui !== 'race') return;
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
  if (state.mapsOpen) closeMaps();
  else if (state.garageOpen) closeGarage();
  else if (state.ui === 'race') pauseRace();
  else if (state.ui === 'paused') resumeRace();
}

$('#btn-start').addEventListener('click', startRace);
$('#btn-pause').addEventListener('click', pauseRace);
$('#btn-resume').addEventListener('click', resumeRace);
$('#btn-restart').addEventListener('click', startRace);
$('#btn-to-menu').addEventListener('click', toMenu);
$('#btn-again').addEventListener('click', startRace);
$('#btn-finish-menu').addEventListener('click', toMenu);

document.addEventListener('visibilitychange', () => {
  if (document.hidden && state.ui === 'race') pauseRace();
});

// ---------- HUD ----------
let lastCoins = 0;
let lastHud: Hud = { scene: 'menu' };

export const getLastHud = () => lastHud;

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
  setText(
    el.nitroHint,
    active
      ? `${perfect ? 'ИДЕАЛЬНО' : 'АКТИВНО'}${stage > 1 ? ` ×${stage}` : ''}`
      : nitro >= 0.7
        ? 'ГОТОВ · ЖМИ'
        : 'НАКОПИ 70%+',
  );
  el.nitroBar.setAttribute('aria-valuenow', String(Math.round(nitro * 100)));

  const place = hud.place ?? 1;
  setText(el.place, String(place));
  toggle(el.placeBox, 'first', place === 1);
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
  toggle(el.tagAir, 'on', !!hud.airborne);
  toggle(el.tagNitro, 'on', active);
  toggle(el.tagNitro, 'perfect', active && perfect);
  setText(
    el.tagNitro,
    active ? `${perfect ? 'ИДЕАЛЬНЫЙ НИТРО' : 'НИТРО'}${stage > 1 ? ` ×${stage}` : ''}` : 'НИТРО',
  );
  el.tint.style.opacity = active ? (perfect ? '1' : '0.55') : '0';
  toggle(el.wreck, 'hidden', !hud.wreck);
  toggle(el.wrongWay, 'hidden', !hud.wrongWay);
  if (hud.wrongWay) {
    setText(el.wrongWayTimer, `ВОЗВРАТ НА ТРАССУ ЧЕРЕЗ ${Math.ceil(Math.max(0, hud.wrongIn ?? 0))} С`);
  }
  const dmg = Math.max(0, Math.min(100, hud.damage ?? 0));
  el.damageFill.style.width = `${dmg.toFixed(1)}%`;
  setText(el.damageVal, `${Math.round(dmg)}%`);
  el.damageBox.setAttribute('aria-valuenow', String(Math.round(dmg)));
  el.damageBox.classList.toggle('high', dmg >= 70);
  el.damageBox.classList.toggle('danger', dmg >= 100);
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
      showToast('НОКДАУН! +НИТРО', 'gold', 1100);
      break;
    case 'jump':
      break;
    case 'land':
      if (ev.v >= 0.75) showToast('ЧИСТОЕ ПРИЗЕМЛЕНИЕ +НИТРО', 'gold', 1200);
      break;
    case 'crash':
      flash('crash');
      if (ev.v > 0) showToast(`УРОН −${Math.round(ev.v)}%`, 'pink', 800);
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

function onFinish(hud: Hud) {
  const place = hud.finishPlace || hud.place || 1;
  const coins = (hud.coins ?? 0) * 10 + (PLACE_BONUS[place] ?? 200) + (hud.nearMisses ?? 0) * 25;
  const data = {
    place,
    time: hud.finishTime || hud.time || 0,
    coins,
    miss: hud.nearMisses ?? 0,
  };
  clearTimeout(finishT);
  finishT = window.setTimeout(() => {
    if (state.ui !== 'race') return;
    showFinish(data);
  }, 1100);
}

function showFinish(data: { place: number; time: number; coins: number; miss: number }) {
  setText(el.finishPlace, String(data.place));
  const stars = starsForPlace(data.place);
  if (el.finishStars) {
    el.finishStars.innerHTML = [0, 1, 2].map((i) => `<i${i < stars ? ' class="on"' : ''}>★</i>`).join('');
    el.finishStars.setAttribute('aria-label', `Звёзды за заезд: ${stars} из 3`);
  }
  setText(el.finishTime, fmtTime(data.time));
  setText(el.finishCoins, String(data.coins));
  setText(el.finishMiss, String(data.miss));
  const mapId = getCurrentMapId();
  const best = readBest(mapId);
  const isRecord = !best || data.time < best.time;
  if (isRecord) {
    const splits = splitTimes.length ? [...splitTimes, data.time] : [];
    writeBest(mapId, { time: data.time, place: data.place, splits });
  }
  toggle(el.finishRecord, 'hidden', !isRecord);
  addCoins(data.coins);
  clearInputs();
  setUi('finish');
}
