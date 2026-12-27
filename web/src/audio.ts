// WebAudio backend: synthesized engine, one-shot mp3 cues from the Rust mixer,
// and a lazy HTMLAudio playlist driving the menu mini-player.

import { wasmAudioCue, wasmAudioJson, wasmSetSettings } from './api';
import { el, setText } from './dom';
import { readAudioSettings, saveAudioSettings, type AudioSettings } from './storage';

type Cue = { id: string; gain: number; pitch: number };
type EngineState = { on: boolean; rpm: number; gain: number; nitro: boolean };
type AudioPayload = { cues?: Cue[]; engine?: EngineState };
type Track = { id: number; title: string; artist: string; file: string };

let settings: AudioSettings = readAudioSettings();
let ctx: AudioContext | null = null;
let master: GainNode | null = null;
let sfxBus: GainNode | null = null;
let engineGain: GainNode | null = null;
let engineFilter: BiquadFilterNode | null = null;
const engineOsc: OscillatorNode[] = [];
const buffers = new Map<string, AudioBuffer>();
let ready = false;
let unlocked = false;
let loading: Promise<void> | null = null;
let engineOn = false;
let cueTotal = 0;
const lastCues: string[] = [];

// ---- music playlist ----
let musicBase = '';
let tracks: Track[] = [];
let trackIndex = 0;
let musicEl: HTMLAudioElement | null = null;
let trackFile = '';
let musicError = 0;

const fmtClock = (t: number) => {
  if (!Number.isFinite(t) || t < 0) t = 0;
  const m = Math.floor(t / 60);
  const s = Math.floor(t % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
};

function applyVolumes() {
  if (master) master.gain.value = settings.muted ? 0 : 1;
  if (sfxBus) sfxBus.gain.value = settings.sfx ? (settings.sfx_vol / 100) * 0.9 : 0;
  if (musicEl) musicEl.volume = settings.music && !settings.muted ? 0.42 * (settings.music_vol / 100) : 0;
}

function currentTrack(): Track | null {
  return tracks[trackIndex] ?? null;
}

function syncPlayerUi() {
  const t = currentTrack();
  const dur = musicEl?.duration ?? 0;
  const cur = musicEl?.currentTime ?? 0;
  const playing = !!musicEl && !musicEl.paused && !musicEl.ended;
  const has = !!t;
  const seek = el.plSeek;
  const total = Number.isFinite(dur) && dur > 0 ? dur : 0;
  setText(el.plTitle, t ? t.title : 'Плейлист загружается');
  setText(el.plArtist, t ? t.artist : '');
  setText(el.plTime, total ? `${fmtClock(cur)} / ${fmtClock(total)}` : has ? '0:00' : '—');
  setText(el.plToggle, playing ? '❚❚' : '▶');
  el.plToggle.setAttribute('aria-label', playing ? 'Пауза' : 'Играть');
  el.plToggle.setAttribute('aria-pressed', String(playing));
  el.plToggle.classList.toggle('playing', playing);
  if (seek) {
    const max = 1000;
    const val = total ? Math.round(Math.max(0, Math.min(1, cur / total)) * max) : 0;
    if (document.activeElement !== seek || !total) seek.value = String(val);
    seek.disabled = !total;
    seek.setAttribute('aria-valuetext', total ? `${fmtClock(cur)} из ${fmtClock(total)}` : 'нет трека');
  }
  if (el.plPrev) el.plPrev.disabled = tracks.length < 2;
  if (el.plNext) el.plNext.disabled = tracks.length < 2;
}

function syncSoundUi() {
  const btn = el.btnSoundPause;
  if (btn) {
    btn.textContent = settings.muted ? 'ЗВУК ВЫКЛ' : 'ЗВУК ВКЛ';
    btn.setAttribute('aria-pressed', String(!settings.muted));
    btn.title = settings.muted ? 'Включить звук' : 'Выключить звук';
    btn.classList.toggle('off', settings.muted);
  }
  if (el.plMute) {
    el.plMute.setAttribute('aria-pressed', String(settings.muted));
    el.plMute.title = settings.muted ? 'Включить звук' : 'Выключить звук';
    el.plMute.textContent = settings.muted ? '🔇' : '🔊';
    el.plMute.classList.toggle('off', settings.muted);
  }
  if (el.plTitle) {
    const root = el.player;
    if (root) root.classList.toggle('muted', settings.muted);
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
  syncPlayerUi();
}

function syncWasmSettings() {
  if (!ready) return;
  try {
    wasmSetSettings(JSON.stringify(settings));
  } catch (e) {
    console.warn('audio settings:', e);
  }
}

function ensureMusicEl(): HTMLAudioElement | null {
  if (musicEl) return musicEl;
  if (typeof Audio === 'undefined' || !musicBase) return null;
  const a = new Audio();
  a.preload = 'metadata';
  a.addEventListener('timeupdate', syncPlayerUi);
  a.addEventListener('durationchange', syncPlayerUi);
  a.addEventListener('loadedmetadata', syncPlayerUi);
  a.addEventListener('play', syncPlayerUi);
  a.addEventListener('pause', syncPlayerUi);
  a.addEventListener('ended', () => {
    if (tracks.length) playerNext();
  });
  a.addEventListener('error', () => {
    if (!a.src) return;
    musicError++;
    console.warn('music failed:', currentTrack()?.file);
    syncPlayerUi();
  });
  musicEl = a;
  return a;
}

function loadTrackSrc() {
  const t = currentTrack();
  if (!t) return;
  const a = ensureMusicEl();
  if (!a) return;
  if (trackFile !== t.file) {
    trackFile = t.file;
    a.src = musicBase + t.file;
    a.load();
  }
}

function playCurrent() {
  if (!tracks.length) return;
  const a = ensureMusicEl();
  if (!a) return;
  loadTrackSrc();
  applyVolumes();
  syncPlayerUi();
  void a.play().catch(() => {
    syncPlayerUi();
  });
}

function startMusic() {
  const want = unlocked && settings.music && !settings.muted && tracks.length > 0;
  if (want) {
    if (!musicEl || musicEl.paused) playCurrent();
  } else if (musicEl && !musicEl.paused) {
    musicEl.pause();
  }
  applyVolumes();
  syncPlayerUi();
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

export function unlockAudio(autoPlay = true) {
  unlocked = true;
  if (ctx && ctx.state === 'suspended') void ctx.resume().catch(() => {});
  if (autoPlay) startMusic();
  else syncPlayerUi();
}

// ---------- mini player controls ----------
export function playerToggle() {
  if (!tracks.length) return;
  if (musicEl && !musicEl.paused) {
    musicEl.pause();
    syncPlayerUi();
    return;
  }
  if (settings.muted || !settings.music) setSettings({ muted: false, music: true });
  unlockAudio();
  if (!musicEl || musicEl.paused) playCurrent();
}

function switchTrack(delta: number) {
  if (tracks.length < 2) return;
  const wasPlaying = !!musicEl && !musicEl.paused;
  trackIndex = (trackIndex + delta + tracks.length) % tracks.length;
  trackFile = '';
  if (wasPlaying) {
    playCurrent();
  } else {
    if (musicEl) {
      musicEl.pause();
      musicEl.removeAttribute('src');
      musicEl.load();
    }
    syncPlayerUi();
  }
}

export function playerNext() {
  switchTrack(1);
}

export function playerPrev() {
  switchTrack(-1);
}

export function playerSeek(fraction: number) {
  const a = musicEl;
  const dur = a?.duration ?? 0;
  if (!a || !Number.isFinite(dur) || dur <= 0) return;
  a.currentTime = Math.max(0, Math.min(1, fraction)) * dur;
  syncPlayerUi();
}

export function playerState() {
  const t = currentTrack();
  return {
    index: trackIndex,
    total: tracks.length,
    id: t?.id ?? -1,
    title: t?.title ?? '',
    artist: t?.artist ?? '',
    file: t?.file ?? '',
    playing: !!musicEl && !musicEl.paused && !musicEl.ended,
    current: musicEl?.currentTime ?? 0,
    duration: musicEl && Number.isFinite(musicEl.duration) ? musicEl.duration : 0,
    errors: musicError,
  };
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
  const base = new URL('./assets/audio/', document.baseURI).href;
  musicBase = new URL('./assets/music/', document.baseURI).href;
  // Playlist manifest is tiny: fetch immediately so the player shows the first title.
  const musicManifestP = fetch(musicBase + 'manifest.json')
    .then((r) => (r.ok ? r.json() : null))
    .then((m: { tracks?: Track[] } | null) => {
      if (m?.tracks?.length) {
        tracks = m.tracks;
        trackIndex = 0;
        syncPlayerUi();
        if (unlocked && settings.music && !settings.muted) playCurrent();
      }
    })
    .catch((e) => console.warn('music manifest unavailable:', e));
  try {
    const res = await fetch(base + 'manifest.json');
    if (!res.ok) throw new Error(`audio manifest HTTP ${res.status}`);
    const man = (await res.json()) as { music: string; cues: Record<string, string> };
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
  await musicManifestP;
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
    musicPlaying: !!musicEl && !musicEl.paused && !musicEl.ended,
    settings: { ...settings },
    player: playerState(),
  };
}

const fromPlayer = (e: Event) => {
  const t = e.target;
  return !!t && typeof t === 'object' && 'closest' in t && !!(t as Element).closest('#player');
};
// Taps on player controls unlock WebAudio but leave play/pause to the button handler.
window.addEventListener('pointerdown', (e) => unlockAudio(!fromPlayer(e)), { capture: true });
window.addEventListener('keydown', (e) => unlockAudio(!fromPlayer(e)), { capture: true });
el.btnSoundPause?.addEventListener('click', () => toggleSound());
el.volMusic?.addEventListener('input', () => setVolume('music', Number(el.volMusic.value)));
el.volSfx?.addEventListener('input', () => setVolume('sfx', Number(el.volSfx.value)));
el.plToggle?.addEventListener('click', () => playerToggle());
el.plPrev?.addEventListener('click', () => {
  uiCue('click');
  playerPrev();
});
el.plNext?.addEventListener('click', () => {
  uiCue('click');
  playerNext();
});
el.plMute?.addEventListener('click', () => toggleSound());
el.plSeek?.addEventListener('input', () => {
  playerSeek(Number(el.plSeek.value) / 1000);
});
syncPlayerUi();
