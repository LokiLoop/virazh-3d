// WebAudio backend: music loop, one-shot mp3 cues from the Rust mixer and a
// synthesized engine voice. Per-frame data comes from WASM `audio_json()`.

import { wasmAudioCue, wasmAudioJson, wasmSetSettings } from './api';
import { el, setText } from './dom';
import { readAudioSettings, saveAudioSettings, type AudioSettings } from './storage';

type Cue = { id: string; gain: number; pitch: number };
type EngineState = { on: boolean; rpm: number; gain: number; nitro: boolean };
type AudioPayload = { cues?: Cue[]; engine?: EngineState };

let settings: AudioSettings = readAudioSettings();
let ctx: AudioContext | null = null;
let master: GainNode | null = null;
let sfxBus: GainNode | null = null;
let engineGain: GainNode | null = null;
let engineFilter: BiquadFilterNode | null = null;
const engineOsc: OscillatorNode[] = [];
const buffers = new Map<string, AudioBuffer>();
let musicEl: HTMLAudioElement | null = null;
let ready = false;
let unlocked = false;
let loading: Promise<void> | null = null;
let engineOn = false;
let cueTotal = 0;
const lastCues: string[] = [];

function applyVolumes() {
  if (master) master.gain.value = settings.muted ? 0 : 1;
  if (sfxBus) sfxBus.gain.value = settings.sfx ? (settings.sfx_vol / 100) * 0.9 : 0;
  if (musicEl) musicEl.volume = settings.music && !settings.muted ? 0.42 * (settings.music_vol / 100) : 0;
}

function syncSoundUi() {
  for (const btn of [el.btnSound, el.btnSoundPause]) {
    if (!btn) continue;
    btn.textContent = settings.muted ? 'ЗВУК ВЫКЛ' : 'ЗВУК ВКЛ';
    btn.setAttribute('aria-pressed', String(!settings.muted));
    btn.title = settings.muted ? 'Включить звук' : 'Выключить звук';
    btn.classList.toggle('off', settings.muted);
  }
  if (el.volMusic) {
    const mv = String(settings.music_vol);
    if (el.volMusic.value !== mv) el.volMusic.value = mv;
    setText(el.volMusicVal, mv);
  }
  if (el.volSfx) {
    const sv = String(settings.sfx_vol);
    if (el.volSfx.value !== sv) el.volSfx.value = sv;
    setText(el.volSfxVal, sv);
  }
}

function syncWasmSettings() {
  if (!ready) return;
  try {
    wasmSetSettings(JSON.stringify(settings));
  } catch (e) {
    console.warn('audio settings:', e);
  }
}

function startMusic() {
  if (!musicEl) return;
  const want = unlocked && settings.music && !settings.muted;
  if (want) void musicEl.play().catch(() => {});
  else musicEl.pause();
  applyVolumes();
}

function setSettings(next: Partial<AudioSettings>) {
  settings = { ...settings, ...next };
  saveAudioSettings(settings);
  syncWasmSettings();
  applyVolumes();
  startMusic();
  syncSoundUi();
}

export function getAudioSettings(): AudioSettings {
  return { ...settings };
}

export function toggleSound() {
  const next = !settings.muted;
  setSettings({ muted: next });
  if (!next) {
    unlockAudio();
    uiCue('click');
  }
}

export function setMuted(muted: boolean) {
  setSettings({ muted });
}

export function setVolume(kind: 'music' | 'sfx', value: number) {
  const v = Math.max(0, Math.min(100, Math.round(value)));
  setSettings(kind === 'music' ? { music_vol: v } : { sfx_vol: v });
}

export function unlockAudio() {
  unlocked = true;
  if (ctx && ctx.state === 'suspended') void ctx.resume().catch(() => {});
  startMusic();
}

export function audioBoot(): Promise<void> {
  ready = true;
  syncWasmSettings();
  syncSoundUi();
  applyVolumes();
  if (!loading) loading = load();
  return loading;
}

async function load(): Promise<void> {
  const Ctor =
    window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  try {
    if (Ctor) ctx = new Ctor();
  } catch (e) {
    console.warn('webaudio unavailable:', e);
  }
  if (ctx) {
    master = ctx.createGain();
    master.connect(ctx.destination);
    sfxBus = ctx.createGain();
    sfxBus.connect(master);
    engineGain = ctx.createGain();
    engineGain.gain.value = 0;
    engineFilter = ctx.createBiquadFilter();
    engineFilter.type = 'lowpass';
    engineFilter.frequency.value = 400;
    engineFilter.Q.value = 1.2;
    engineGain.connect(engineFilter);
    engineFilter.connect(sfxBus);
    for (const [type, detune, mul] of [
      ['sawtooth', 0, 1],
      ['square', 7, 0.45],
    ] as const) {
      const osc = ctx.createOscillator();
      osc.type = type;
      osc.frequency.value = 45;
      osc.detune.value = detune;
      const g = ctx.createGain();
      g.gain.value = mul;
      osc.connect(g);
      g.connect(engineGain);
      osc.start();
      engineOsc.push(osc);
    }
  }
  applyVolumes();
  try {
    const base = new URL('./assets/audio/', document.baseURI).href;
    const res = await fetch(base + 'manifest.json');
    if (!res.ok) throw new Error(`audio manifest HTTP ${res.status}`);
    const man = (await res.json()) as { music: string; cues: Record<string, string> };
    musicEl = new Audio(base + man.music);
    musicEl.loop = true;
    musicEl.preload = 'auto';
    applyVolumes();
    startMusic();
    if (ctx) {
      const c = ctx;
      await Promise.all(
        Object.entries(man.cues).map(async ([id, file]) => {
          try {
            const r = await fetch(base + file);
            if (!r.ok) return;
            const buf = await c.decodeAudioData(await r.arrayBuffer());
            buffers.set(id, buf);
          } catch (e) {
            console.warn('audio cue failed:', id, e);
          }
        }),
      );
    }
  } catch (e) {
    console.warn('audio unavailable:', e);
  }
}

function playCue(c: Cue) {
  lastCues.push(c.id);
  if (lastCues.length > 24) lastCues.shift();
  cueTotal++;
  if (!ctx || !sfxBus || !settings.sfx || settings.muted || settings.sfx_vol <= 0) return;
  const buf = buffers.get(c.id);
  if (!buf) return;
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.playbackRate.value = Math.max(0.25, Math.min(3, c.pitch || 1));
  const g = ctx.createGain();
  g.gain.value = Math.max(0, Math.min(2, c.gain || 1));
  src.connect(g);
  g.connect(sfxBus);
  src.start();
}

function updateEngine(e: EngineState | undefined) {
  const on = !!e?.on && unlocked;
  engineOn = on;
  if (!ctx || !engineGain || !engineFilter || !engineOsc.length) return;
  const t = ctx.currentTime;
  const rpm = e?.rpm ?? 0.16;
  const freq = 34 + rpm * 170;
  engineOsc[0]?.frequency.setTargetAtTime(freq, t, 0.04);
  engineOsc[1]?.frequency.setTargetAtTime(freq * 2.02, t, 0.04);
  engineGain.gain.setTargetAtTime(on ? Math.max(0, e?.gain ?? 0) * 0.5 : 0, t, 0.08);
  engineFilter.frequency.setTargetAtTime(260 + rpm * 1500 + (e?.nitro ? 500 : 0), t, 0.08);
}

/** Drains queued cues/engine telemetry from the Rust mixer and applies them. */
export function flushAudio() {
  if (!ready) return;
  let raw: string;
  try {
    raw = wasmAudioJson();
  } catch {
    return;
  }
  if (!raw || raw === '{}') return;
  let p: AudioPayload;
  try {
    p = JSON.parse(raw) as AudioPayload;
  } catch {
    return;
  }
  if (p.cues) for (const c of p.cues) playCue(c);
  updateEngine(p.engine);
}

/** Plays a UI cue immediately (click/confirm/deny/pause/play). */
export function uiCue(name: 'click' | 'confirm' | 'deny' | 'pause' | 'play') {
  if (!ready) return;
  try {
    wasmAudioCue(name);
  } catch {
    return;
  }
  flushAudio();
}

export function audioDebug() {
  return {
    supported: !!ctx,
    state: ctx?.state ?? 'none',
    unlocked,
    loaded: buffers.size,
    cuesPlayed: cueTotal,
    lastCues: [...lastCues],
    engineOn,
    music: !!musicEl,
    musicPlaying: !!musicEl && !musicEl.paused,
    settings: { ...settings },
  };
}

window.addEventListener('pointerdown', () => unlockAudio(), { capture: true });
window.addEventListener('keydown', () => unlockAudio(), { capture: true });
el.btnSound?.addEventListener('click', () => toggleSound());
el.btnSoundPause?.addEventListener('click', () => toggleSound());
el.volMusic?.addEventListener('input', () => setVolume('music', Number(el.volMusic.value)));
el.volSfx?.addEventListener('input', () => setVolume('sfx', Number(el.volSfx.value)));
