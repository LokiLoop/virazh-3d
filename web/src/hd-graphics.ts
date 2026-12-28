// Lazy HD graphics pack: loaded on demand via dynamic import when the HD profile is enabled.
// The heavy lifting lives in the WGSL shaders (12-tap soft shadows refreshed every frame,
// 9-tap bloom, sharper clearcoat, FXAA unsharp); this chunk switches the Rust profile on/off.

import { wasmSetHd } from './api';

export const HD_PROFILE = Object.freeze({
  shadows: 'pcfs-12tap-per-frame',
  bloom: 'gauss-9tap',
  tone: 'soft-scurve',
  aa: 'fxaa-unsharp',
  clearcoat: 'sharp-280',
});

let active = false;

export function setHdGraphics(on: boolean): boolean {
  wasmSetHd(on);
  active = on;
  document.body.classList.toggle('hd-graphics', on);
  window.dispatchEvent(new CustomEvent('virazh:hd', { detail: { active: on, profile: HD_PROFILE } }));
  return active;
}

export function hdGraphicsActive(): boolean {
  return active;
}
