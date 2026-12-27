// Input: keyboard (arrows/AD steer, Shift/Down brake, Space nitro) and multi-touch zones.
// Asphalt-style: hold brake while steering at speed to drift; nitro stacks up to 3 stages.

import { wasmSetInput } from './api';
import { el } from './dom';
import { state } from './state';

const keys = { left: false, right: false, nitro: false, brake: false };
let steerTouch = 0;
let touchNitro = false;
let touchBrake = false;
const zonePointers = { left: new Set<number>(), right: new Set<number>() };
const nitroPointers = new Set<number>();
const brakePointers = new Set<number>();
let lastSent = '';

export function computeInput() {
  let steer = (keys.right ? 1 : 0) - (keys.left ? 1 : 0);
  steer += steerTouch;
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
  nitroPointers.clear();
  brakePointers.clear();
  steerTouch = 0;
  touchNitro = touchBrake = false;
  el.steerLeft.classList.remove('down');
  el.steerRight.classList.remove('down');
  el.btnNitro.classList.remove('down');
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
  bindHold(el.btnNitro, nitroPointers, () => {
    touchNitro = nitroPointers.size > 0;
    el.btnNitro.classList.toggle('down', touchNitro);
  });
  bindHold(el.btnBrake, brakePointers, () => {
    touchBrake = brakePointers.size > 0;
    el.btnBrake.classList.toggle('down', touchBrake);
  });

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
