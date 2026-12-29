// Shared DOM handles and small formatting helpers.

export const $ = <T extends HTMLElement>(sel: string) => document.querySelector<T>(sel)!;
export const canvas = $<HTMLCanvasElement>('#view');

export const el = {
  loading: $('#loading'),
  fatal: $('#fatal'),
  menu: $('#menu'),
  menuBest: $('#menu-best'),
  hud: $('#hud'),
  touch: $('#touch'),
  pause: $('#pause'),
  finish: $('#finish'),
  tint: $('#tint'),
  flash: $('#flash'),
  placeBox: $('#hud-place-box'),
  place: $('#hud-place'),
  lapCur: $('#hud-lap-cur'),
  lapTotal: $('#hud-lap-total'),
  lapWord: $('#hud-lap-word'),
  progressFill: $('#hud-progress-fill'),
  progressDot: $('#hud-progress-dot'),
  time: $('#hud-time'),
  coins: $('#hud-coins'),
  coinsBox: $('#hud-coins-box'),
  speed: $('#hud-speed'),
  nitroWrap: $('#nitro-wrap'),
  nitroBar: $('#nitro-meter'),
  nitroFill: $('#hud-nitro-fill'),
  nitroHint: $('#nitro-hint'),
  tagDrift: $('#tag-drift'),
  tagNitro: $('#tag-nitro'),
  countdown: $('#countdown'),
  toast: $('#toast'),
  split: $('#hud-split'),
  wreck: $('#wreck'),
  wrongWay: $('#wrong-way'),
  wrongWayTimer: $('#wrong-way-timer'),
  damageBox: $('#hud-damage-box'),
  damageFill: $('#hud-damage-fill'),
  damageVal: $('#hud-damage-val'),
  minimap: $<HTMLCanvasElement>('#minimap'),
  finishPlace: $('#finish-place'),
  finishStars: $('#finish-stars'),
  finishTime: $('#finish-time'),
  finishCoins: $('#finish-coins'),
  finishMiss: $('#finish-miss'),
  finishRecord: $('#finish-record'),
  steerLeft: $('#steer-left'),
  steerRight: $('#steer-right'),
  btnNitro: $('#btn-nitro'),
  btnBrake: $('#btn-brake'),
  garage: $('#garage'),
  garageBases: $('#garage-bases'),
  garageModels: $('#garage-models'),
  garageKicker: $('#garage-kicker'),
  garageTitle: $('#garage-title'),
  garageName: $('#garage-name'),
  garageClass: $('#garage-class'),
  garagePrice: $('#garage-price'),
  garagePriceLabel: $('#garage-price-label'),
  garageStats: $('#garage-stats'),
  garageBlurb: $('#garage-blurb'),
  garageAction: $<HTMLButtonElement>('#garage-action'),
  garageCoins: $('#garage-coins-val'),
  garagePr: $('#garage-pr'),
  garagePrDelta: $('#garage-pr-delta'),
  garageTabs: $('#garage-tabs'),
  garagePanes: $('#garage-panes'),
  garageClose: $('#garage-close'),
  menuCoins: $('#menu-coins-val'),
  menuCarCard: $('#btn-car-card'),
  menuCarName: $('#menu-car-name'),
  menuCarClass: $('#menu-car-class'),
  menuCarStats: $('#menu-car-stats'),
  menuCarPr: $('#menu-car-pr'),
  btnStart: $<HTMLButtonElement>('#btn-start'),
  btnGarage: $('#btn-garage'),
  btnMaps: $('#btn-maps'),
  btnTrack: $('#btn-track'),
  mapName: $('#map-name'),
  mapMeta: $('#map-meta'),
  mapStage: $('#map-stage'),
  maps: $('#maps'),
  mapsKicker: $('#maps-kicker'),
  mapsGrid: $('#maps-grid'),
  btnMapsClose: $('#btn-maps-close'),
  btnSoundPause: $('#btn-sound-pause'),
  tiltRow: $('#tilt-row'),
  btnTilt: $<HTMLButtonElement>('#btn-tilt'),
  volMusic: $<HTMLInputElement>('#vol-music'),
  onboarding: $('#onboarding'),
  onbStart: $<HTMLButtonElement>('#onb-start'),
  onbMenu: $<HTMLButtonElement>('#onb-menu'),
  hub: $('#hub'),
  hubKicker: $('#hub-kicker'),
  hubTitle: $('#hub-title'),
  hubBody: $('#hub-body'),
  hubClose: $('#hub-close'),
  hudMode: $('#hud-mode'),
  hudGhost: $('#hud-ghost'),
  hudGhostDelta: $('#hud-ghost-delta'),
  hudTutorial: $('#hud-tutorial'),
  photoBar: $('#photo-bar'),
  btnPhoto: $('#btn-photo'),
  finishExtra: $('#finish-extra'),
  btnShare: $<HTMLButtonElement>('#btn-share'),
  btnDaily: $<HTMLButtonElement>('#btn-daily'),
  dailyChipSub: $('#daily-chip-sub'),
  btnEvents: $<HTMLButtonElement>('#btn-events'),
  btnWeekly: $<HTMLButtonElement>('#btn-weekly'),
  btnSeason: $<HTMLButtonElement>('#btn-season'),
  btnShop: $<HTMLButtonElement>('#btn-shop'),
  btnCommunity: $<HTMLButtonElement>('#btn-community'),
  btnSettings: $<HTMLButtonElement>('#btn-settings'),
  btnReduceShake: $<HTMLButtonElement>('#btn-reduce-shake'),
  btnReduceFlash: $<HTMLButtonElement>('#btn-reduce-flash'),
  volSfx: $<HTMLInputElement>('#vol-sfx'),
  volMusicVal: $('#vol-music-val'),
  volSfxVal: $('#vol-sfx-val'),
  player: $('#player'),
  racePlayer: $('#race-player'),
  plPrev: $<HTMLButtonElement>('#pl-prev'),
  plToggle: $<HTMLButtonElement>('#pl-toggle'),
  plNext: $<HTMLButtonElement>('#pl-next'),
  plTitle: $('#pl-title'),
  plArtist: $('#pl-artist'),
  plSeek: $<HTMLInputElement>('#pl-seek'),
  plTime: $('#pl-time'),
  plMute: $<HTMLButtonElement>('#pl-mute'),
};

export const isTouch = matchMedia('(pointer: coarse)').matches || 'ontouchstart' in window;
if (isTouch) document.body.classList.add('touch');

export const fmtTime = (t: number) => {
  const m = Math.floor(t / 60);
  const s = Math.floor(t % 60);
  const cs = Math.floor((t * 100) % 100);
  return `${m}:${String(s).padStart(2, '0')}.${String(cs).padStart(2, '0')}`;
};

export const setText = (node: HTMLElement, text: string) => {
  if (node.textContent !== text) node.textContent = text;
};

export const toggle = (node: Element, cls: string, on: boolean) => {
  if (node.classList.contains(cls) !== on) node.classList.toggle(cls, on);
};

export function show(node: HTMLElement) {
  node.classList.remove('hidden');
}

export function hide(node: HTMLElement) {
  node.classList.add('hidden');
}
