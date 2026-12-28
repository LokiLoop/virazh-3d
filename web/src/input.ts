// Input: keyboard (arrows/AD steer, Shift/Down brake, Space nitro), multi-touch zones
// and accelerometer steering (tilt left/right in landscape).
// Asphalt-style: tap brake while steering at speed to enter/exit drift; nitro stacks up to 3 stages.

import { wasmSetInput } from './api';
import { el, isTouch } from './dom';
import { state } from './state';
import { readTilt, saveTilt } from './storage';

const keys = { left: false, right: false, nitro: false, brake: false };
let steerTouch = 0;
let touchNitro = false;
let touchBrake = false;
const zonePointers = { left: new Set<number>(), right: new Set<number>() };
const brakePointers = new Set<number>();
let lastSent = '';

// ---------- tilt steering ----------
// Lateral gravity component along the logical screen-right axis, calibrated against the
// grip at race start/resume; manual keys/buttons override tilt while held.
const DEG = Math.PI / 180;
const TILT_DEADZONE = 0.05; // ~3 deg before steering starts
const TILT_FULL = 0.38; // ~22 deg to full lock
const TILT_SMOOTH = 0.28; // low-pass per orientation event

type TiltPermission = 'unknown' | 'granted' | 'denied';
type PermissionCtor = { requestPermission?: () => Promise<string> };

const tiltSupported = isTouch && 'DeviceOrientationEvent' in window;
let tiltEnabled = tiltSupported && readTilt();
let tiltListening = false;
let tiltArmed = true;
let tiltHasData = false;
let tiltRaw = 0;
let tiltZero = 0;
let tiltSteer = 0;
let tiltPermission: TiltPermission = 'unknown';
let tiltPending = false;
let tiltRequest: Promise<boolean | null> | null = null;

function logicalRightAngle(): number {
  // Legacy `window.orientation` uses the standard counter-clockwise angle; iOS 16.4+
  // reports `screen.orientation.angle` with the opposite sign, so prefer the legacy value.
  const legacy = (window as Window & { orientation?: number }).orientation;
  const so = screen.orientation as ScreenOrientation | undefined;
  let a = typeof legacy === 'number' && Number.isFinite(legacy) ? legacy : (so?.angle ?? 0);
  // CSS force-land rotates the viewport 90 deg clockwise in portrait clients.
  if (document.body.classList.contains('force-land')) a += 90;
  return a * DEG;
}

function tiltFromEvent(e: DeviceOrientationEvent): number | null {
  const b = e.beta;
  const g = e.gamma;
  if (b == null || g == null || !Number.isFinite(b) || !Number.isFinite(g)) return null;
  const t = logicalRightAngle();
  const br = b * DEG;
  const gr = g * DEG;
  // Gravity in device coords (cos b sin g, -sin b, -cos b cos g) dotted with the logical
  // screen-right axis (cos t, -sin t, 0).
  return Math.cos(br) * Math.sin(gr) * Math.cos(t) + Math.sin(br) * Math.sin(t);
}

function onOrientation(e: DeviceOrientationEvent) {
  if (!tiltEnabled) return;
  const raw = tiltFromEvent(e);
  if (raw === null) return;
  tiltHasData = true;
  tiltRaw = raw;
  if (tiltArmed) {
    tiltZero = raw;
    tiltArmed = false;
  }
  const x = raw - tiltZero;
  const mag = Math.min(1, Math.max(0, (Math.abs(x) - TILT_DEADZONE) / (TILT_FULL - TILT_DEADZONE)));
  const target = x < 0 ? -mag : mag;
  tiltSteer += (target - tiltSteer) * TILT_SMOOTH;
  if (Math.abs(tiltSteer) < 0.001) tiltSteer = 0;
}

function recenterTilt() {
  tiltArmed = true;
  tiltSteer = 0;
}

function attachTilt() {
  if (tiltListening) return;
  window.addEventListener('deviceorientation', onOrientation);
  tiltListening = true;
}

function detachTilt() {
  if (!tiltListening) return;
  window.removeEventListener('deviceorientation', onOrientation);
  tiltListening = false;
}

function updateTiltButton() {
  el.tiltRow.classList.toggle('hidden', !tiltSupported);
  el.btnTilt.classList.toggle('off', !tiltEnabled);
  el.btnTilt.setAttribute('aria-pressed', String(tiltEnabled));
  el.btnTilt.disabled = tiltPending;
  el.btnTilt.textContent = tiltEnabled ? 'ВКЛ' : 'ВЫКЛ';
  el.btnTilt.title = tiltPending
    ? 'Запрос доступа к датчику…'
    : tiltSupported
      ? 'Управление наклоном телефона'
      : 'Датчик недоступен';
}

function setTilt(on: boolean) {
  tiltEnabled = on && tiltSupported;
  saveTilt(tiltEnabled);
  if (tiltEnabled) {
    attachTilt();
    recenterTilt();
  } else {
    detachTilt();
    recenterTilt();
    tiltHasData = false;
    tiltRaw = 0;
    tiltZero = 0;
  }
  updateTiltButton();
}

/** true granted, false denied, null = request failed (retry on a later gesture). */
async function askTiltPermission(): Promise<boolean | null> {
  if (!tiltSupported) return false;
  const ctor = window.DeviceOrientationEvent as unknown as PermissionCtor;
  if (typeof ctor.requestPermission !== 'function') {
    tiltPermission = 'granted';
    return true;
  }
  try {
    const res = await ctor.requestPermission();
    if (res === 'granted') {
      tiltPermission = 'granted';
      return true;
    }
    tiltPermission = 'denied';
    return false;
  } catch {
    return null;
  }
}

function requestTiltOnce(): Promise<boolean | null> {
  if (tiltRequest) return tiltRequest;
  tiltPending = true;
  updateTiltButton();
  tiltRequest = askTiltPermission().then((ok) => {
    tiltPending = false;
    tiltRequest = null;
    updateTiltButton();
    return ok;
  });
  return tiltRequest;
}

export async function toggleTilt() {
  if (tiltPending || !tiltSupported) return;
  if (tiltEnabled) {
    setTilt(false);
    return;
  }
  const ok = await requestTiltOnce();
  if (ok === true) setTilt(true);
}

/** Call from a user gesture entering/resuming a race: iOS asks for sensor permission here, neutral grip is recalibrated. */
export async function prepareTilt() {
  if (!tiltEnabled || !tiltSupported) return;
  recenterTilt();
  if (tiltPermission === 'granted') return;
  if (tiltPermission === 'denied') {
    setTilt(false);
    return;
  }
  const ok = await requestTiltOnce();
  if (ok === true) recenterTilt();
  else if (ok === false) setTilt(false);
}

export function tiltState() {
  return {
    supported: tiltSupported,
    enabled: tiltEnabled,
    pending: tiltPending,
    permission: tiltPermission,
    angle: Math.round(logicalRightAngle() / DEG),
    raw: tiltRaw,
    zero: tiltZero,
    steer: tiltSteer,
  };
}

// ---------- input merge ----------
export function computeInput() {
  let steer = (keys.right ? 1 : 0) - (keys.left ? 1 : 0);
  steer += steerTouch;
  if (steer === 0 && tiltEnabled) steer = tiltSteer;
  steer = Math.max(-1, Math.min(1, steer));
  const nitro = keys.nitro || touchNitro;
  const brake = keys.brake || touchBrake;
  const sig = `${steer}|${nitro}|${brake}`;
  if (sig !== lastSent) {
    lastSent = sig;
    wasmSetInput(steer, nitro, brake);
  }
  return { nitro, brake, steer };
}

export function clearInputs() {
  keys.left = keys.right = keys.nitro = keys.brake = false;
  zonePointers.left.clear();
  zonePointers.right.clear();
  brakePointers.clear();
  steerTouch = 0;
  touchNitro = touchBrake = false;
  window.clearTimeout(nitroPulseT);
  nitroPulseT = 0;
  resetNitroDrag();
  el.btnNitro.classList.remove('down', 'firing');
  el.steerLeft.classList.remove('down');
  el.steerRight.classList.remove('down');
  el.btnBrake.classList.remove('down');
  lastSent = '';
  wasmSetInput(0, false, false);
}

const refreshSteerTouch = () => {
  steerTouch = (zonePointers.right.size > 0 ? 1 : 0) - (zonePointers.left.size > 0 ? 1 : 0);
  steerView();
};
const steerView = () => {
  el.steerLeft.classList.toggle('down', zonePointers.left.size > 0);
  el.steerRight.classList.toggle('down', zonePointers.right.size > 0);
};

function bindZone(node: HTMLElement, set: Set<number>) {
  node.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    node.setPointerCapture(e.pointerId);
    set.add(e.pointerId);
    refreshSteerTouch();
  });
  const up = (e: PointerEvent) => {
    set.delete(e.pointerId);
    refreshSteerTouch();
  };
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  node.addEventListener('lostpointercapture', up);
}

// ---------- nitro button: swipe up (logical) or tap ----------
const NITRO_SWIPE = 38; // logical px to arm
const NITRO_TAP = 10;
let nitroPointer: number | null = null;
let nitroStartX = 0;
let nitroStartY = 0;
let nitroMoved = 0;
let nitroProgress = 0;
let nitroPulseT = 0;

// In forced landscape the app is rotated 90deg clockwise; logical up = physical +X.
function logicalDelta(px: number, py: number) {
  return document.body.classList.contains('force-land') ? { dx: py, dy: -px } : { dx: px, dy: py };
}

function resetNitroDrag() {
  nitroPointer = null;
  nitroMoved = 0;
  nitroProgress = 0;
  el.btnNitro.classList.remove('dragging', 'armed');
  el.btnNitro.style.transform = '';
  el.btnNitro.style.setProperty('--nt-progress', '0');
}

function fireNitro() {
  window.clearTimeout(nitroPulseT);
  touchNitro = true;
  el.btnNitro.classList.add('firing', 'down');
  el.btnNitro.style.transform = '';
  el.btnNitro.style.setProperty('--nt-progress', '0');
  nitroPulseT = window.setTimeout(() => {
    nitroPulseT = 0;
    touchNitro = false;
    el.btnNitro.classList.remove('firing', 'down');
  }, 90);
}

function bindNitro(node: HTMLElement) {
  node.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    e.preventDefault();
    if (nitroPointer !== null) return;
    nitroPointer = e.pointerId;
    try { node.setPointerCapture(e.pointerId); } catch { /* ignore */ }
    nitroStartX = e.clientX;
    nitroStartY = e.clientY;
    nitroMoved = 0;
    nitroProgress = 0;
    node.classList.add('dragging');
    node.classList.remove('armed');
    node.style.transform = '';
    node.style.setProperty('--nt-progress', '0');
  });
  node.addEventListener('pointermove', (e) => {
    if (e.pointerId !== nitroPointer) return;
    const d = logicalDelta(e.clientX - nitroStartX, e.clientY - nitroStartY);
    nitroMoved = Math.max(nitroMoved, Math.hypot(d.dx, d.dy));
    const up = Math.max(0, -d.dy);
    nitroProgress = Math.min(1, up / NITRO_SWIPE);
    const lift = Math.min(up, 56);
    const scale = 1 + 0.05 * nitroProgress;
    node.style.transform = `translate3d(0, ${(-lift).toFixed(1)}px, 0) scale(${scale.toFixed(3)})`;
    node.style.setProperty('--nt-progress', nitroProgress.toFixed(3));
    node.classList.toggle('armed', nitroProgress >= 1);
  });
  const finish = (e: PointerEvent, cancelled: boolean) => {
    if (e.pointerId !== nitroPointer) return;
    const fire = !cancelled && (nitroProgress >= 1 || nitroMoved < NITRO_TAP);
    resetNitroDrag();
    if (node.hasPointerCapture?.(e.pointerId)) {
      try { node.releasePointerCapture(e.pointerId); } catch { /* ignore */ }
    }
    if (fire) fireNitro();
  };
  node.addEventListener('pointerup', (e) => finish(e, false));
  node.addEventListener('pointercancel', (e) => finish(e, true));
  node.addEventListener('lostpointercapture', (e) => finish(e, true));
  node.addEventListener('click', (e) => {
    if (e.detail === 0) fireNitro();
  });
}

function bindHold(node: HTMLElement, set: Set<number>, onChange: () => void) {
  node.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    node.setPointerCapture(e.pointerId);
    set.add(e.pointerId);
    onChange();
  });
  const up = (e: PointerEvent) => {
    set.delete(e.pointerId);
    onChange();
  };
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  node.addEventListener('lostpointercapture', up);
}

export function initInput(h: { onEscape: () => void }) {
  bindZone(el.steerLeft, zonePointers.left);
  bindZone(el.steerRight, zonePointers.right);
  bindNitro(el.btnNitro);
  bindHold(el.btnBrake, brakePointers, () => {
    touchBrake = brakePointers.size > 0;
    el.btnBrake.classList.toggle('down', touchBrake);
  });

  el.btnTilt.addEventListener('click', () => {
    void toggleTilt();
  });
  const onOrientationChange = () => {
    if (tiltEnabled) recenterTilt();
  };
  window.addEventListener('orientationchange', onOrientationChange);
  screen.orientation?.addEventListener('change', onOrientationChange);
  if (tiltEnabled) attachTilt();
  updateTiltButton();

  window.addEventListener('keydown', (e) => {
    if (e.code === 'Escape') {
      h.onEscape();
      return;
    }
    if (state.ui !== 'race') return;
    switch (e.code) {
      case 'ArrowLeft':
      case 'KeyA':
        keys.left = true;
        e.preventDefault();
        break;
      case 'ArrowRight':
      case 'KeyD':
        keys.right = true;
        e.preventDefault();
        break;
      case 'Space':
      case 'ShiftLeft':
      case 'ShiftRight':
      case 'ArrowDown':
      case 'KeyS':
      case 'ArrowUp':
      case 'KeyW':
      case 'ControlLeft':
      case 'ControlRight':
        e.preventDefault();
        break;
    }
    if (e.code === 'Space') keys.nitro = true;
    if (e.code === 'ShiftLeft' || e.code === 'ShiftRight' || e.code === 'ArrowDown' || e.code === 'KeyS') keys.brake = true;
  });
  window.addEventListener('keyup', (e) => {
    switch (e.code) {
      case 'ArrowLeft':
      case 'KeyA':
        keys.left = false;
        break;
      case 'ArrowRight':
      case 'KeyD':
        keys.right = false;
        break;
      case 'Space':
        keys.nitro = false;
        break;
      case 'ShiftLeft':
      case 'ShiftRight':
      case 'ArrowDown':
      case 'KeyS':
        keys.brake = false;
        break;
    }
  });
  window.addEventListener('blur', () => {
    clearInputs();
  });
  document.addEventListener('contextmenu', (e) => e.preventDefault());
}
