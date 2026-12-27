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
  tagAir: $('#tag-air'),
  tagNitro: $('#tag-nitro'),
  countdown: $('#countdown'),
  toast: $('#toast'),
  split: $('#hud-split'),
  wreck: $('#wreck'),
  minimap: $<HTMLCanvasElement>('#minimap'),
  finishPlace: $('#finish-place'),
  finishTime: $('#finish-time'),
  finishCoins: $('#finish-coins'),
  finishMiss: $('#finish-miss'),
  finishRecord: $('#finish-record'),
  steerLeft: $('#steer-left'),
  steerRight: $('#steer-right'),
  btnNitro: $('#btn-nitro'),
  btnDrift: $('#btn-drift'),
  garage: $('#garage'),
  garageBases: $('#garage-bases'),
  garageModels: $('#garage-models'),
  garageName: $('#garage-name'),
  garageClass: $('#garage-class'),
  garagePrice: $('#garage-price'),
  garageStats: $('#garage-stats'),
  garageBlurb: $('#garage-blurb'),
  btnMaps: $('#btn-maps'),
  mapName: $('#map-name'),
  mapMeta: $('#map-meta'),
  maps: $('#maps'),
  mapsGrid: $('#maps-grid'),
  btnMapsClose: $('#btn-maps-close'),
  progressTrack: $('.progress-track'),
  btnSound: $('#btn-sound'),
  btnSoundPause: $('#btn-sound-pause'),
  volMusic: $<HTMLInputElement>('#vol-music'),
  volSfx: $<HTMLInputElement>('#vol-sfx'),
  volMusicVal: $('#vol-music-val'),
  volSfxVal: $('#vol-sfx-val'),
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
