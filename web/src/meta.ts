// Meta-game layer: daily/weekly tracks, ghosts, challenge codes, seasons, missions,
// cosmetic shop, settings, metrics, share cards and replay export/import.
// Pure storage/logic (no DOM imports) so it can be exercised from tests.

import type { Hud, MapShape, SeedInfo } from './api';
import { state } from './state';
import { readCoins, addCoins, spendCoins, readBest, starsForPlace } from './storage';
import { STAR_GAIN_BONUS } from './progression';

// ---------- small utils ----------
export type StorageLike = Pick<Storage, 'getItem' | 'setItem'>;
const store = (): StorageLike => {
  try {
    if (typeof localStorage !== 'undefined') return localStorage;
  } catch {
    /* ignore */
  }
  const mem = new Map<string, string>();
  return { getItem: (k) => mem.get(k) ?? null, setItem: (k, v) => void mem.set(k, v) };
};
export function readJson<T>(key: string, fallback: T): T {
  try {
    const raw = store().getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}
export function writeJson(key: string, value: unknown) {
  try {
    store().setItem(key, JSON.stringify(value));
  } catch {
    /* ignore */
  }
}
export function hash32(str: string): number {
  let h = 2166136261 >>> 0;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h >>> 0;
}
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

export const dayKey = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
export function weekKey(d = new Date()) {
  const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  const day = t.getUTCDay() || 7;
  t.setUTCDate(t.getUTCDate() + 4 - day);
  const yearStart = new Date(Date.UTC(t.getUTCFullYear(), 0, 1));
  const week = Math.ceil(((t.getTime() - yearStart.getTime()) / 86400000 + 1) / 7);
  return `${t.getUTCFullYear()}-W${String(week).padStart(2, '0')}`;
}

// ---------- settings ----------
export type Quality = 'auto' | 'low' | 'med' | 'high';
export type ControlsLayout = 'right' | 'left' | 'split';
export type ControlsSize = 's' | 'm' | 'l';
export type Difficulty = 'easy' | 'normal' | 'hard' | 'extreme';
export const DIFFICULTY_RUST: Record<Difficulty, 0 | 1 | 2 | 3> = { easy: 0, normal: 1, hard: 2, extreme: 3 };
export type Settings = {
  quality: Quality;
  reduceShake: boolean;
  reduceFlash: boolean;
  hd: boolean;
  controls: ControlsLayout;
  controlsSize: ControlsSize;
  hudMinimap: boolean;
  hudPlayer: boolean;
  hudTags: boolean;
  hudHints: boolean;
  /** Race length in laps (1..=20; records and ghosts keep only 1-lap runs). */
  laps: number;
  /** Rival AI skill level. */
  difficulty: Difficulty;
};
const SETTINGS_KEY = 'virazh3d.settings';
export function readSettings(): Settings {
  const s = readJson<Partial<Settings>>(SETTINGS_KEY, {});
  return {
    quality: s.quality === 'low' || s.quality === 'med' || s.quality === 'high' ? s.quality : 'auto',
    reduceShake: !!s.reduceShake,
    reduceFlash: !!s.reduceFlash,
    hd: !!s.hd,
    controls: s.controls === 'left' || s.controls === 'split' ? s.controls : 'right',
    controlsSize: s.controlsSize === 's' || s.controlsSize === 'l' ? s.controlsSize : 'm',
    hudMinimap: s.hudMinimap !== false,
    hudPlayer: s.hudPlayer !== false,
    hudTags: s.hudTags !== false,
    hudHints: s.hudHints !== false,
    laps: Number.isFinite(Number(s.laps)) ? Math.max(1, Math.min(20, Math.round(Number(s.laps)))) : 1,
    difficulty: s.difficulty === 'easy' || s.difficulty === 'hard' || s.difficulty === 'extreme' ? s.difficulty : 'normal',
  };
}
export function writeSettings(s: Settings) {
  writeJson(SETTINGS_KEY, s);
}
/** Resolves the quality preset to a concrete level, render scale and Rust quality index. */
export function resolveQuality(s: Settings = readSettings()): { level: 'low' | 'med' | 'high'; rust: 0 | 1 | 2; scale: number } {
  let level: 'low' | 'med' | 'high';
  if (s.quality === 'auto') {
    const touch = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;
    level = touch ? 'med' : 'high';
  } else level = s.quality;
  return level === 'low' ? { level, rust: 0, scale: 0.65 } : level === 'med' ? { level, rust: 1, scale: 0.85 } : { level, rust: 2, scale: 1 };
}

// ---------- ghost & boards ----------
export type GhostSample = [number, number, number, number]; // t, s, d, heading
export type GhostRec = { map: string; time: number; samples: GhostSample[] };
export type BoardEntry = { n: string; t: number; ts: number; car?: string; pr?: number };
const GHOST_STEP = 0.08;

export function ghostKey(scope: string) {
  return `virazh3d.ghost.${scope}`;
}
export function readGhost(scope: string): GhostRec | null {
  const g = readJson<GhostRec | null>(ghostKey(scope), null);
  if (!g || !Array.isArray(g.samples) || g.samples.length < 2 || !(g.time > 0)) return null;
  return g;
}
export function writeGhost(scope: string, rec: GhostRec) {
  writeJson(ghostKey(scope), rec);
}
export function readBoard(scope: string): BoardEntry[] {
  const list = readJson<BoardEntry[]>('virazh3d.board.' + scope, []);
  return Array.isArray(list) ? list.filter((e) => e && typeof e.t === 'number' && e.t > 0).sort((a, b) => a.t - b.t) : [];
}
export function addToBoard(scope: string, name: string, time: number, meta?: { car?: string; pr?: number }): number {
  const list = readBoard(scope);
  const t = +time.toFixed(2);
  const car = meta?.car?.trim().slice(0, 32) || undefined;
  const pr = meta?.pr && Number.isFinite(meta.pr) && meta.pr > 0 ? Math.round(meta.pr) : undefined;
  const mine = list.find((e) => e.n === name);
  if (mine) {
    if (mine.t <= t) return list.indexOf(mine) + 1;
    mine.t = t;
    mine.ts = Date.now();
    if (car) mine.car = car;
    if (pr) mine.pr = pr;
  } else {
    list.push({ n: name, t, ts: Date.now(), ...(car ? { car } : {}), ...(pr ? { pr } : {}) });
  }
  list.sort((a, b) => a.t - b.t);
  const top = list.slice(0, 20);
  writeJson('virazh3d.board.' + scope, top);
  const idx = top.findIndex((e) => e.n === name);
  return idx >= 0 ? idx + 1 : top.length + 1;
}

/** Deterministic pace ghost for a target time over a track of `length` metres. */
export function synthGhost(length: number, time: number): GhostSample[] {
  const n = 64;
  const out: GhostSample[] = [];
  const L = Math.max(200, length);
  for (let i = 0; i < n; i++) {
    const u = i / (n - 1);
    out.push([+(u * time).toFixed(3), +(u * L).toFixed(2), +(Math.sin(u * 9) * 2.4).toFixed(2), 0]);
  }
  return out;
}

// ---------- daily / weekly / seed ----------
export function dailySeed(day = dayKey()): number {
  return hash32('daily:' + day) & 0x7fffffff;
}
export function weeklySeed(week = weekKey()): number {
  return hash32('weekly:' + week) & 0x7fffffff;
}
export const dailyScope = (day = dayKey()) => `daily:${day}`;
export const weeklyScope = (week = weekKey()) => `weekly:${week}`;
export const seedScope = (seed: number) => `seed:${seed >>> 0}`;
export const mapScope = (id: number) => `map:${id}`;
// ---------- daily events (special rule modes) ----------
export type EventId = 'knockout' | 'drift' | 'elim';
export type EventDef = {
  id: EventId;
  title: string;
  desc: string;
  map: number;
  /** Time limit in seconds (0 = no timer, ends by finish line / elimination). */
  limit: number;
  /** Takedowns, drift seconds or rivals to eliminate depending on the event. */
  need: number;
  rewardCoins: number;
  rewardXp: number;
};
export const ELIM_FIRST = 12;
export const ELIM_TICK = 9;
/** Number of elimination checks that have happened by race time `t` (first at ELIM_FIRST, then every ELIM_TICK). */
export function elimTicksDue(t: number, need: number): number {
  if (t < ELIM_FIRST) return 0;
  return Math.min(need, Math.floor((t - ELIM_FIRST) / ELIM_TICK + 1e-6) + 1);
}
export const EVENTS: EventDef[] = [
  { id: 'knockout', title: 'НОКАУТ-РАШ', desc: 'Сбей 2 соперника в нитро и финишируй за 60 секунд.', map: 0, limit: 60, need: 2, rewardCoins: 800, rewardXp: 40 },
  { id: 'drift', title: 'ДРИФТ-МАСТЕР', desc: 'Набери 2.0 с суммарного дрифта и финишируй за 90 секунд.', map: 4, limit: 90, need: 2, rewardCoins: 700, rewardXp: 35 },
  { id: 'elim', title: 'НА ВЫЖИВАНИЕ', desc: 'Первый выбывает через 12 с, затем каждые 9 с. Не окажись позади всех и останься один.', map: 2, limit: 0, need: 3, rewardCoins: 900, rewardXp: 45 },
];
export const eventById = (id: string | null): EventDef | null => EVENTS.find((e) => e.id === id) ?? null;
export function eventGoalText(ev: EventDef): string {
  if (ev.id === 'knockout') return `${ev.need} нокдауна и финиш за ${ev.limit} с`;
  if (ev.id === 'drift') return `${ev.need.toFixed(1)} с дрифта и финиш за ${ev.limit} с`;
  return `пережить ${ev.need} выбывания (первое через ${ELIM_FIRST} с, далее каждые ${ELIM_TICK} с)`;
}
export type EventDayState = { done: string[]; best: Record<string, number> };
export const eventScope = (id: string, day = dayKey()) => `event:${id}:${day}`;
export function readEventState(day = dayKey()): EventDayState {
  const raw = readJson<Partial<EventDayState>>('virazh3d.events.' + day, {});
  return { done: Array.isArray(raw.done) ? raw.done : [], best: raw.best && typeof raw.best === 'object' ? raw.best : {} };
}

export function dailyTarget(length: number): number {
  return Math.round(length / 43 + 1);
}
export function dailyState(day = dayKey()) {
  return readJson<{ done: boolean; best: number; targetBeaten: boolean }>('virazh3d.daily.' + day, { done: false, best: 0, targetBeaten: false });
}
export function weeklyState(week = weekKey()) {
  return readJson<{ runs: number; best: number }>('virazh3d.weekly.' + week, { runs: 0, best: 0 });
}
export function seedInfo(seed: number): SeedInfo | null {
  const local = readJson<SeedInfo | null>('virazh3d.seedinfo.' + seed, null);
  return local && local.id === seed ? local : null;
}
export function cacheSeedInfo(info: SeedInfo) {
  writeJson('virazh3d.seedinfo.' + info.id, info);
}

// ---------- community gallery (local) ----------
export type CommunityTrack = { seed: number; name: string; author: string; length: number; biome: string; accent: string; votes: number; ts: number };
const COMMUNITY_KEY = 'virazh3d.community';
export function readCommunity(): CommunityTrack[] {
  const list = readJson<CommunityTrack[]>(COMMUNITY_KEY, []);
  return Array.isArray(list) ? list.filter((c) => c && typeof c.seed === 'number').sort((a, b) => b.votes - a.votes || b.ts - a.ts) : [];
}
export function publishTrack(t: Omit<CommunityTrack, 'votes' | 'ts'>): CommunityTrack {
  const list = readCommunity();
  const existing = list.find((c) => c.seed === t.seed);
  if (existing) return existing;
  const rec: CommunityTrack = { ...t, votes: 1, ts: Date.now() };
  list.push(rec);
  writeJson(COMMUNITY_KEY, list.slice(0, 60));
  return rec;
}
export function voteTrack(seed: number, delta = 1): CommunityTrack[] {
  const list = readCommunity();
  const voted = readJson<number[]>('virazh3d.community.voted', []);
  if (voted.includes(seed)) return list;
  const rec = list.find((c) => c.seed === seed);
  if (rec) rec.votes += delta;
  voted.push(seed);
  writeJson('virazh3d.community.voted', voted);
  writeJson(COMMUNITY_KEY, list);
  return list;
}

// ---------- challenge codec ----------
// c1.<map>.<timeMs base36>.<base64url 3 bytes/sample: s 12b, d 5b, h 7b>
// u1.<seed> — seed track invite.
const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';
export function b64urlEncode(bytes: Uint8Array): string {
  let out = '';
  for (let i = 0; i < bytes.length; i += 3) {
    const a = bytes[i];
    const b = i + 1 < bytes.length ? bytes[i + 1] : 0;
    const c = i + 2 < bytes.length ? bytes[i + 2] : 0;
    out += B64[a >> 2] + B64[((a & 3) << 4) | (b >> 4)];
    if (i + 1 < bytes.length) out += B64[((b & 15) << 2) | (c >> 6)];
    if (i + 2 < bytes.length) out += B64[c & 63];
  }
  return out;
}
export function b64urlDecode(str: string): Uint8Array {
  const lut: Record<string, number> = {};
  for (let i = 0; i < B64.length; i++) lut[B64[i]] = i;
  const out: number[] = [];
  for (let i = 0; i < str.length; i += 4) {
    const c0 = lut[str[i]] ?? 0;
    const c1 = lut[str[i + 1]] ?? 0;
    const c2 = str[i + 2] !== undefined ? (lut[str[i + 2]] ?? 0) : -1;
    const c3 = str[i + 3] !== undefined ? (lut[str[i + 3]] ?? 0) : -1;
    out.push((c0 << 2) | (c1 >> 4));
    if (c2 >= 0) out.push(((c1 & 15) << 4) | (c2 >> 2));
    if (c2 >= 0 && c3 >= 0) out.push(((c2 & 3) << 6) | c3);
  }
  return new Uint8Array(out);
}

export function encodeChallenge(map: number, time: number, samples: GhostSample[]): string {
  const src = samples.slice().sort((a, b) => a[0] - b[0]).filter((p) => p[0] >= 0 && p[0] <= time + 0.5);
  const maxN = 88;
  const step = Math.max(1, Math.ceil(src.length / maxN));
  const picked: GhostSample[] = [];
  for (let i = 0; i < src.length; i += step) picked.push(src[i]);
  if (src.length && picked[picked.length - 1] !== src[src.length - 1]) picked.push(src[src.length - 1]);
  const bytes = new Uint8Array(picked.length * 3);
  picked.forEach((p, i) => {
    const s = clamp(Math.round(p[1]), 0, 4095);
    const d = clamp(Math.round((p[2] + 8) * 4), 0, 31);
    const h = clamp(Math.round((p[3] / (Math.PI * 2) + 0.5) * 127), 0, 127);
    bytes[i * 3] = s >> 4;
    bytes[i * 3 + 1] = ((s & 15) << 4) | (d >> 1);
    bytes[i * 3 + 2] = ((d & 1) << 7) | h;
  });
  return `c1.${map >>> 0}.${Math.max(1, Math.round(time * 1000)).toString(36)}.${b64urlEncode(bytes)}`;
}

export type Challenge = { code: string; map: number; time: number; samples: GhostSample[] };
export function decodeChallenge(code: string): Challenge | null {
  const parts = code.trim().split('.');
  if (parts.length !== 4 || parts[0] !== 'c1') return null;
  const map = Number(parts[1]);
  const ms = parseInt(parts[2], 36);
  if (!Number.isFinite(map) || !(ms > 0) || ms > 600000 || parts[3].length > 480) return null;
  const time = ms / 1000;
  const bytes = b64urlDecode(parts[3]);
  const n = Math.floor(bytes.length / 3);
  if (n < 2) return null;
  const samples: GhostSample[] = [];
  for (let i = 0; i < n; i++) {
    const s = (bytes[i * 3] << 4) | (bytes[i * 3 + 1] >> 4);
    const d = (((bytes[i * 3 + 1] & 15) << 1) | (bytes[i * 3 + 2] >> 7)) / 4 - 8;
    const h = ((bytes[i * 3 + 2] & 127) / 127 - 0.5) * Math.PI * 2;
    samples.push([+(time * (i / (n - 1))).toFixed(3), s, +d.toFixed(2), +h.toFixed(3)]);
  }
  return { code: `c1.${map}.${parts[2]}.${parts[3]}`, map, time, samples };
}
export const seedInvite = (seed: number) => `u1.${seed >>> 0}`;
export function parseSeedInvite(code: string): number | null {
  const m = /^u1\.(\d+)$/.exec(code.trim());
  if (!m) return null;
  const n = Number(m[1]);
  return Number.isFinite(n) && n >= 0 && n <= 0xffffffff ? n : null;
}

// ---------- launch payload parsing ----------
export type Launch = { code: string | null; daily: boolean; weekly: boolean; challenge: Challenge | null; seed: number | null };
export function parseLaunch(search: string, startParam?: string | null): Launch {
  const q = new URLSearchParams(search);
  const raw = (q.get('challenge') || q.get('startapp') || startParam || '').trim();
  let code: string | null = null;
  let challenge: Challenge | null = null;
  let seed: number | null = null;
  if (raw) {
    const c = decodeChallenge(raw);
    if (c) {
      challenge = c;
      code = c.code;
    } else {
      const s = parseSeedInvite(raw);
      if (s !== null) {
        seed = s;
        code = seedInvite(s);
      }
    }
  }
  const track = q.get('track');
  if (seed === null && track) {
    const s = parseSeedInvite(track) ?? (/^\d+$/.test(track) ? Number(track) : null);
    if (s !== null && Number.isFinite(s)) {
      seed = s;
      code = seedInvite(s);
    }
  }
  return { code, daily: q.get('daily') === '1', weekly: q.get('weekly') === '1', challenge, seed };
}

// ---------- run lifecycle: ghost recording ----------
let recording: { scope: string; samples: GhostSample[]; lastT: number; lastS: number } | null = null;
export const isRecording = () => !!recording;
export type BeginOpts = { ghost?: GhostSample[] | null; replay?: boolean };

export function beginRun(scope: string, _opts: BeginOpts = {}) {
  recording = { scope, samples: [], lastT: -1, lastS: 0 };
}
export function resetRecording() {
  recording = null;
}
export function recordGhostSample(hud: Hud) {
  if (!recording || hud.scene !== 'race' || hud.phase !== 'racing') return;
  const t = hud.time ?? 0;
  const s = hud.s ?? 0;
  const d = hud.d ?? 0;
  const h = hud.heading ?? 0;
  if (recording.samples.length && t - recording.lastT < GHOST_STEP - 0.005) return;
  // s wraps around the loop near the finish line: clamp against backwards jumps.
  const sAdj = recording.samples.length && s < recording.lastS - 100 ? recording.lastS : s;
  recording.lastT = t;
  recording.lastS = sAdj;
  recording.samples.push([+t.toFixed(3), +sAdj.toFixed(2), +d.toFixed(2), +h.toFixed(3)]);
  if (recording.samples.length > 3600) recording.samples.shift();
}
export function currentGhost(): GhostSample[] {
  return recording ? recording.samples.map((p) => [...p] as GhostSample) : [];
}

/** Resolves which ghost to race against for the current mode/scope and starts recording. */
export function prepareRaceGhost(): GhostSample[] {
  let ghost: GhostSample[] | null = null;
  if (state.raceMode === 'challenge' && state.challenge) {
    ghost = state.challenge.ghost;
  } else if (state.raceMode === 'daily' || state.raceMode === 'weekly') {
    const rec = readGhost(state.raceScope);
    if (rec) ghost = rec.samples;
    else if (state.trackLength > 0) {
      const target = state.raceMode === 'daily' ? dailyTarget(state.trackLength) : Number(readJson<{ best?: number }>('virazh3d.seedbest.' + state.raceScope, {}).best ?? 0);
      if (target > 0) ghost = synthGhost(state.trackLength, target);
    }
  } else if (state.raceMode === 'seed') {
    ghost = readGhost(state.raceScope)?.samples ?? null;
  } else {
    ghost = readGhost(state.raceScope)?.samples ?? null;
  }
  beginRun(state.raceScope, { ghost });
  return ghost ?? [];
}

// ---------- finish summary ----------
export type RaceSummary = {
  scope: string;
  mode: string;
  mapName: string;
  place: number;
  time: number;
  coins: number;
  drift: number;
  driftBest: number;
  takedowns: number;
  perfectNitros: number;
  nearMisses: number;
  record: boolean;
  targetBeaten: boolean;
  target: number | null;
  challengeCode: string | null;
  boardRank: number | null;
  missionsDone: string[];
  passXp: number;
  eventDone: boolean;
  eventTitle: string | null;
  eventReward: number;
  eventXp: number;
  starBonus: number;
  car: string;
  pr: number;
};
export type FinishInput = {
  place: number;
  time: number;
  coinsBase: number;
  mapName: string;
  drift: number;
  driftBest: number;
  takedowns: number;
  perfectNitros: number;
  nearMisses: number;
  /** Rivals removed in the elimination event mode. */
  eliminated?: number;
  playerOut?: boolean;
  car?: string;
  pr?: number;
};

export function finishRun(inp: FinishInput): RaceSummary {
  const scope = state.raceScope;
  const mode = state.raceMode;
  const today = dayKey();
  const samples = recording && recording.scope === scope ? recording.samples.slice() : [];
  let record = false;
  let targetBeaten = false;
  let target: number | null = null;
  let coins = inp.coinsBase;
  let boardRank: number | null = null;
  let challengeCode: string | null = null;
  let eventDone = false;
  let eventTitle: string | null = null;
  let eventReward = 0;
  let eventXpGain = 0;
  let starBonus = 0;
  const toBoard = (scopeKey: string) => addToBoard(scopeKey, 'ТЫ', inp.time, { car: inp.car, pr: inp.pr });

  if (mode === 'daily') {
    const st = dailyState(today);
    target = state.trackLength > 0 ? dailyTarget(state.trackLength) : null;
    targetBeaten = target !== null && inp.time <= target;
    if (!st.done || inp.time < st.best) record = true;
    if (targetBeaten && !st.targetBeaten) coins += 500;
    writeJson('virazh3d.daily.' + today, { done: true, best: st.best ? Math.min(st.best, inp.time) : inp.time, targetBeaten: st.targetBeaten || targetBeaten });
    boardRank = toBoard(dailyScope(today));
  } else if (mode === 'weekly') {
    const wk = weekKey();
    const st = weeklyState(wk);
    record = !st.best || inp.time < st.best;
    writeJson('virazh3d.weekly.' + wk, { runs: st.runs + 1, best: st.best ? Math.min(st.best, inp.time) : inp.time });
    const board = readBoard(weeklyScope(wk));
    if (!board.some((e) => e.n === 'ТЫ' && Math.abs(e.t - inp.time) < 0.005)) boardRank = toBoard(weeklyScope(wk));
  } else if (mode === 'challenge' && state.challenge) {
    target = state.challenge.time;
    targetBeaten = inp.time <= target;
    record = targetBeaten;
    if (targetBeaten) coins += 400;
    challengeCode = state.challenge.code;
    toBoard('challenge:' + state.challenge.code.slice(0, 40));
  } else if (mode === 'event' && state.raceEvent) {
    const ev = eventById(state.raceEvent);
    if (ev) {
      eventTitle = ev.title;
      const elim = inp.eliminated ?? 0;
      const inTime = ev.limit <= 0 || inp.time <= ev.limit;
      eventDone =
        ev.id === 'knockout'
          ? !inp.playerOut && inTime && inp.takedowns >= ev.need
          : ev.id === 'drift'
            ? !inp.playerOut && inTime && inp.drift >= ev.need
            : !inp.playerOut && elim >= ev.need;
      if (eventDone) {
        const st = readEventState(today);
        record = !st.best[ev.id] || inp.time < st.best[ev.id];
        if (record) st.best[ev.id] = inp.time;
        if (!st.done.includes(ev.id)) {
          st.done.push(ev.id);
          coins += ev.rewardCoins;
          eventReward = ev.rewardCoins;
          eventXpGain = ev.rewardXp;
        }
        writeJson('virazh3d.events.' + today, st);
        boardRank = toBoard(eventScope(ev.id, today));
        trackMetric('events');
      }
    }
  } else if (state.raceLaps > 1) {
    // Multi-lap runs: no single-lap records, stars or ghosts.
    record = false;
  } else {
    const key = scope.startsWith('seed:') ? 'virazh3d.seedbest.' + scope : '';
    const mapId = Number(scope.replace('map:', ''));
    if (key) {
      const st = readJson<{ best?: number }>(key, {});
      record = !st.best || inp.time < st.best;
      if (record) writeJson(key, { best: inp.time });
      toBoard(scope);
    } else if (Number.isFinite(mapId)) {
      const best = readBest(mapId);
      record = !best || inp.time < best.time;
      const oldStars = best ? starsForPlace(best.place) : 0;
      const newStars = starsForPlace(inp.place);
      if (record && newStars > oldStars) {
        starBonus = (newStars - oldStars) * STAR_GAIN_BONUS;
        coins += starBonus;
      }
    }
  }

  // Ghost: keep the best run per scope (single-lap only).
  if (state.raceLaps <= 1 && samples.length >= 2) {
    const prev = readGhost(scope);
    if (!prev || inp.time < prev.time) writeGhost(scope, { map: mode === 'sprint' ? scope : `${mode}:${scope}`, time: inp.time, samples });
    const seed = state.raceSeed !== null ? state.raceSeed : state.challenge?.seed ?? null;
    if (mode === 'sprint' && state.raceSeed === null) challengeCode = encodeChallenge(Number(scope.replace('map:', '')) || 0, inp.time, samples);
    else if (seed !== null) challengeCode = seedInvite(seed);
  } else if (state.challenge) {
    challengeCode = state.challenge.code;
  }

  const missionsDone = applyMissions({
    drift: inp.drift,
    takedowns: inp.takedowns,
    perfectNitros: inp.perfectNitros,
    nearMisses: inp.nearMisses,
    finishes: 1,
    daily: mode === 'daily' ? 1 : 0,
    weekly: mode === 'weekly' ? 1 : 0,
  });
  const passXp = addPassXp(10 + (inp.place === 1 ? 8 : inp.place <= 3 ? 4 : 0) + Math.min(10, Math.floor(inp.drift)) + eventXpGain);
  trackMetric('finishes');
  trackMetric(`mode:${mode}`);
  if (challengeCode) trackMetric('challengeCodes');
  return {
    scope,
    mode,
    mapName: inp.mapName,
    place: inp.place,
    time: inp.time,
    coins,
    drift: inp.drift,
    driftBest: inp.driftBest,
    takedowns: inp.takedowns,
    perfectNitros: inp.perfectNitros,
    nearMisses: inp.nearMisses,
    record,
    targetBeaten,
    target,
    challengeCode,
    boardRank,
    missionsDone,
    passXp,
    eventDone,
    eventTitle,
    eventReward,
    eventXp: eventXpGain,
    starBonus,
    car: inp.car ?? '',
    pr: inp.pr ?? 0,
  };
}

// ---------- missions & season pass ----------
export type MissionDef = { id: string; text: string; target: number; stat: keyof MissionCounters; coins: number };
export type MissionCounters = { drift: number; takedowns: number; perfectNitros: number; nearMisses: number; finishes: number; daily: number; weekly: number };
const MISSION_POOL: MissionDef[] = [
  { id: 'drift8', text: 'Дрифт 8 секунд', target: 8, stat: 'drift', coins: 200 },
  { id: 'takedowns3', text: '3 нокдауна', target: 3, stat: 'takedowns', coins: 250 },
  { id: 'perfect3', text: 'Perfect nitro ×3', target: 3, stat: 'perfectNitros', coins: 250 },
  { id: 'nearmiss5', text: '5 близких пролётов', target: 5, stat: 'nearMisses', coins: 180 },
  { id: 'finish3', text: '3 заезда', target: 3, stat: 'finishes', coins: 300 },
  { id: 'daily1', text: 'Пройти трассу дня', target: 1, stat: 'daily', coins: 350 },
  { id: 'weekly1', text: 'Заезд недели', target: 1, stat: 'weekly', coins: 200 },
];
export function missionsToday(day = dayKey()): MissionDef[] {
  const h = hash32('missions:' + day);
  const picks: MissionDef[] = [];
  const pool = [...MISSION_POOL];
  let x = h;
  while (picks.length < 3 && pool.length) {
    x = (Math.imul(x, 1664525) + 1013904223) >>> 0;
    picks.push(pool.splice(x % pool.length, 1)[0]);
  }
  return picks;
}
export type MissionState = { day: string; prog: Record<string, number>; claimed: string[] };
export function readMissionState(): MissionState {
  const day = dayKey();
  const st = readJson<MissionState>('virazh3d.missions', { day, prog: {}, claimed: [] });
  if (st.day !== day) return { day, prog: {}, claimed: [] };
  return st;
}
export function applyMissions(delta: Partial<MissionCounters>): string[] {
  const st = readMissionState();
  const done: string[] = [];
  for (const m of missionsToday(st.day)) {
    const prev = st.prog[m.id] ?? 0;
    const next = Math.min(m.target, prev + (delta[m.stat] ?? 0));
    st.prog[m.id] = next;
    if (next >= m.target && !st.claimed.includes(m.id)) done.push(m.id);
  }
  writeJson('virazh3d.missions', st);
  return done;
}
export function missionProgress() {
  const st = readMissionState();
  return missionsToday(st.day).map((m) => ({ ...m, progress: st.prog[m.id] ?? 0, claimed: st.claimed.includes(m.id) }));
}
export function claimMission(id: string): boolean {
  const st = readMissionState();
  const m = missionsToday(st.day).find((x) => x.id === id);
  if (!m || st.claimed.includes(id) || (st.prog[id] ?? 0) < m.target) return false;
  st.claimed.push(id);
  writeJson('virazh3d.missions', st);
  addCoins(m.coins);
  trackMetric('missions_claimed');
  return true;
}

export function seasonInfo(now = new Date()) {
  const epoch = Date.UTC(2026, 0, 5);
  const days = Math.floor((Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) - epoch) / 86400000);
  const idx = Math.max(0, Math.floor(days / 28));
  const start = new Date(epoch + idx * 28 * 86400000);
  const end = new Date(epoch + (idx + 1) * 28 * 86400000 - 86400000);
  const id = `s${idx + 1}`;
  return { id, name: `СЕЗОН ${idx + 1}`, start: dayKey(start), end: dayKey(end) };
}
export const PASS_TIERS: { tier: number; xp: number; label: string; item?: string; coins?: number }[] = [
  { tier: 1, xp: 20, label: '150 МОНЕТ', coins: 150 },
  { tier: 2, xp: 45, label: 'НЕОН «ЦИАН»', item: 'neon:cyan' },
  { tier: 3, xp: 75, label: '250 МОНЕТ', coins: 250 },
  { tier: 4, xp: 110, label: 'КРАСКА «АВРОРА»', item: 'paint:aurora' },
  { tier: 5, xp: 150, label: 'НЕОН «УЛЬТРАФИОЛЕТ»', item: 'neon:violet' },
  { tier: 6, xp: 200, label: '500 МОНЕТ', coins: 500 },
];
export type SeasonState = { id: string; xp: number; claimed: number[] };
export function readSeason(): SeasonState {
  const info = seasonInfo();
  const st = readJson<SeasonState>('virazh3d.season', { id: info.id, xp: 0, claimed: [] });
  if (st.id !== info.id) return { id: info.id, xp: 0, claimed: [] };
  return st;
}
export function addPassXp(n: number): number {
  const st = readSeason();
  st.xp += Math.max(0, n);
  writeJson('virazh3d.season', st);
  return n;
}
export function claimTier(tier: number): boolean {
  const st = readSeason();
  const def = PASS_TIERS.find((t) => t.tier === tier);
  if (!def || st.claimed.includes(tier) || st.xp < def.xp) return false;
  if (def.item && ownsItem(def.item)) return false;
  st.claimed.push(tier);
  writeJson('virazh3d.season', st);
  if (def.item) grantItem(def.item);
  if (def.coins) addCoins(def.coins);
  return true;
}

// ---------- cosmetic shop ----------
export type ShopItem = { id: string; kind: 'neon' | 'paint'; name: string; desc: string; hex: string; coins: number; stars: number };
export const SHOP: ShopItem[] = [
  { id: 'neon:cyan', kind: 'neon', name: 'НЕОН «ЦИАН»', desc: 'Подсветка днища бирюзой', hex: '#2de2ff', coins: 600, stars: 15 },
  { id: 'neon:magenta', kind: 'neon', name: 'НЕОН «МАДЖЕНТА»', desc: 'Розовое сияние под кузовом', hex: '#ff2d95', coins: 600, stars: 15 },
  { id: 'neon:gold', kind: 'neon', name: 'НЕОН «ЗОЛОТО»', desc: 'Тёплый золотой контур', hex: '#ffd44d', coins: 800, stars: 20 },
  { id: 'neon:lime', kind: 'neon', name: 'НЕОН «ЛАЙМ»', desc: 'Кислотная зелёная подсветка', hex: '#9dff3c', coins: 800, stars: 20 },
  { id: 'neon:violet', kind: 'neon', name: 'НЕОН «УЛЬТРАФИОЛЕТ»', desc: 'Фиолетовое свечение', hex: '#7c4dff', coins: 900, stars: 25 },
  { id: 'paint:aurora', kind: 'paint', name: 'КРАСКА «АВРОРА»', desc: 'Премиальный мятный лак', hex: '#59ffb4', coins: 2500, stars: 49 },
  { id: 'paint:chrome', kind: 'paint', name: 'КРАСКА «ХРОМ»', desc: 'Премиальный жидкий металл', hex: '#dfe7f5', coins: 2500, stars: 49 },
  { id: 'paint:plasma', kind: 'paint', name: 'КРАСКА «ПЛАЗМА»', desc: 'Премиальный неоновый пурпур', hex: '#ff4fd8', coins: 3000, stars: 59 },
];
const SHOP_KEY = 'virazh3d.shop';
export function ownedItems(): string[] {
  const list = readJson<string[]>(SHOP_KEY, []);
  return Array.isArray(list) ? list.filter((x) => typeof x === 'string') : [];
}
export function ownsItem(id: string): boolean {
  return id === 'neon:none' || ownedItems().includes(id);
}
export function grantItem(id: string) {
  if (!SHOP.some((s) => s.id === id)) return;
  const list = ownedItems();
  if (!list.includes(id)) writeJson(SHOP_KEY, [...list, id]);
}
export function buyItemWithCoins(id: string): boolean {
  const item = SHOP.find((s) => s.id === id);
  if (!item || ownsItem(id)) return false;
  if (!spendCoins(item.coins)) return false;
  grantItem(id);
  trackMetric('shop_coins');
  return true;
}
/** Credits a Stars purchase after the invoice was paid (called from webhook/client confirmation). */
export function confirmStarsPurchase(id: string): boolean {
  if (!SHOP.some((s) => s.id === id) || ownsItem(id)) return false;
  grantItem(id);
  trackMetric('shop_stars');
  return true;
}

// neon per car
const NEON_KEY = 'virazh3d.neon';
export function readNeon(): Record<string, string> {
  const raw = readJson<Record<string, string>>(NEON_KEY, {});
  return raw && typeof raw === 'object' && !Array.isArray(raw) ? raw : {};
}
export function neonOf(key: number): string {
  return readNeon()[String(key)] ?? 'neon:none';
}
export function setNeon(key: number, id: string) {
  const book = readNeon();
  if (id === 'neon:none' || !SHOP.some((s) => s.id === id && s.kind === 'neon')) delete book[String(key)];
  else book[String(key)] = id;
  writeJson(NEON_KEY, book);
}

// ---------- analytics / metrics ----------
export type Metrics = {
  sessions: number;
  days: string[];
  races: number;
  finishes: number;
  dailyRuns: number;
  weeklyRuns: number;
  challengeOpens: number;
  challengeCodes: number;
  shares: number;
  missionsClaimed: number;
  shopCoins: number;
  shopStars: number;
  events: Record<string, number>;
};
const METRICS_KEY = 'virazh3d.metrics';
export function readMetrics(): Metrics {
  const m = readJson<Partial<Metrics>>(METRICS_KEY, {});
  return {
    sessions: m.sessions ?? 0,
    days: Array.isArray(m.days) ? m.days : [],
    races: m.races ?? 0,
    finishes: m.finishes ?? 0,
    dailyRuns: m.dailyRuns ?? 0,
    weeklyRuns: m.weeklyRuns ?? 0,
    challengeOpens: m.challengeOpens ?? 0,
    challengeCodes: m.challengeCodes ?? 0,
    shares: m.shares ?? 0,
    missionsClaimed: m.missionsClaimed ?? 0,
    shopCoins: m.shopCoins ?? 0,
    shopStars: m.shopStars ?? 0,
    events: m.events ?? {},
  };
}
export function trackMetric(name: keyof Omit<Metrics, 'days' | 'events'> | string, inc = 1) {
  const m = readMetrics();
  if (name === 'days') return;
  if (name in m && typeof (m as unknown as Record<string, unknown>)[name] === 'number') {
    (m as unknown as Record<string, number>)[name] += inc;
  } else {
    m.events = { ...m.events, [name]: (m.events[name] ?? 0) + inc };
  }
  writeJson(METRICS_KEY, m);
}
export function startSession() {
  const m = readMetrics();
  m.sessions += 1;
  const today = dayKey();
  if (!m.days.includes(today)) m.days = [...m.days, today].slice(-90);
  writeJson(METRICS_KEY, m);
}
export function metricsSummary() {
  const m = readMetrics();
  const now = Date.now();
  const d1 = m.days.includes(dayKey(new Date(now + 86400000)));
  const d7 = m.days.some((d) => d === dayKey(new Date(now + 7 * 86400000)));
  return {
    ...m,
    racesPerSession: m.sessions ? +(m.races / m.sessions).toFixed(2) : 0,
    finishRate: m.races ? +(m.finishes / m.races).toFixed(2) : 0,
    challengeRate: m.races ? +(m.challengeOpens / m.races).toFixed(2) : 0,
    d1Next: d1,
    d7Next: d7,
  };
}

// ---------- share card & links ----------
export function shareLandingUrl(code: string | null): string {
  const base = typeof location !== 'undefined' ? location.origin + location.pathname : '';
  return code ? `${base}?challenge=${encodeURIComponent(code)}` : base;
}
export function shareText(summary: RaceSummary): string {
  const code = summary.challengeCode;
  return `VELOCITY X: ${summary.mapName} — ${summary.time.toFixed(2)} с, ${summary.place} место. Побей мой заезд!`;
}
export function shareUrl(summary: RaceSummary): string {
  return shareLandingUrl(summary.challengeCode);
}
export type ShareCardInput = RaceSummary & { carName?: string; coins?: number };
export function drawShareCard(data: ShareCardInput): HTMLCanvasElement | null {
  if (typeof document === 'undefined') return null;
  const c = document.createElement('canvas');
  c.width = 900;
  c.height = 506;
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
  let titleSize = 76;
  const title = data.mapName.toUpperCase();
  g.font = `italic 900 ${titleSize}px Arial Black, Arial, sans-serif`;
  while (titleSize > 34 && g.measureText(title).width > 804) {
    titleSize -= 4;
    g.font = `italic 900 ${titleSize}px Arial Black, Arial, sans-serif`;
  }
  g.fillText(title, 48, 180);
  g.font = '900 110px Arial Black, Arial, sans-serif';
  g.fillStyle = '#2de2ff';
  const timeText = data.time.toFixed(2);
  g.fillText(timeText, 48, 320);
  const timeW = g.measureText(timeText).width;
  g.font = '900 34px Arial, sans-serif';
  g.fillStyle = '#ffffff';
  g.fillText('С', 48 + timeW + 8, 320);
  g.font = '800 28px Arial, sans-serif';
  const statsLine = `МЕСТО ${data.place} · ДРИФТ ${data.drift.toFixed(1)} С · НОКДАУНЫ ${data.takedowns}`;
  let statsSize = 28;
  g.font = `800 ${statsSize}px Arial, sans-serif`;
  while (statsSize > 16 && g.measureText(statsLine).width > 804) {
    statsSize -= 2;
    g.font = `800 ${statsSize}px Arial, sans-serif`;
  }
  g.fillText(statsLine, 48, 382);
  if (data.carName) {
    let carSize = 28;
    const carLine = data.carName.toUpperCase();
    g.font = `800 ${carSize}px Arial, sans-serif`;
    while (carSize > 16 && g.measureText(carLine).width > 804) {
      carSize -= 2;
      g.font = `800 ${carSize}px Arial, sans-serif`;
    }
    g.fillText(carLine, 48, 426);
  }
  g.fillStyle = 'rgba(255,255,255,0.75)';
  g.font = '700 20px monospace';
  const code = data.challengeCode ? data.challengeCode.slice(0, 44) : 'БЕЗ КОДА';
  g.fillText(code, 48, 470);
  g.fillStyle = '#ffd44d';
  g.fillText('ПОБЕЙ МОЙ ЗАЕЗД ▸', 640, 470);
  return c;
}

// ---------- replay export / import ----------
export type ReplayFile = { v: 1; game: 'virazh3d'; scope: string; mode: string; time: number; map: number; seed: number | null; samples: GhostSample[]; challengeCode: string | null };
export function buildReplay(scope: string, mode: string, time: number, map: number, seed: number | null, samples: GhostSample[]): ReplayFile {
  return { v: 1, game: 'virazh3d', scope, mode, time, map, seed, samples, challengeCode: seed !== null ? seedInvite(seed) : encodeChallenge(map, time, samples) };
}
export function parseReplay(text: string): ReplayFile | null {
  try {
    const r = JSON.parse(text) as ReplayFile;
    if (!r || r.v !== 1 || r.game !== 'virazh3d' || !(r.time > 0) || !Array.isArray(r.samples) || r.samples.length < 2) return null;
    const samples: GhostSample[] = [];
    for (const p of r.samples) {
      if (!Array.isArray(p) || p.length < 4 || !p.every((n) => typeof n === 'number' && Number.isFinite(n))) return null;
      samples.push([p[0], p[1], p[2], p[3]]);
    }
    return { ...r, samples };
  } catch {
    return null;
  }
}
export function importReplay(text: string): { ok: boolean; scope?: string; time?: number; updates?: number } {
  const r = parseReplay(text);
  if (!r) return { ok: false };
  const scope = r.mode === 'sprint' ? mapScope(r.map) : r.mode === 'seed' && r.seed !== null ? seedScope(r.seed) : r.scope;
  const prev = readGhost(scope);
  if (!prev || r.time < prev.time) writeGhost(scope, { map: r.scope, time: r.time, samples: r.samples });
  return { ok: true, scope, time: r.time, updates: 1 };
}

// ---------- helpers used by UI ----------
export function shapeLength(shape: MapShape | null): number {
  return shape && shape.length > 0 ? shape.length : 0;
}
export function bestForScope(scope: string): number {
  const g = readGhost(scope);
  return g ? g.time : 0;
}
export function fmtCoins(n: number): string {
  return Math.round(n).toLocaleString('ru-RU');
}
export function readCoinsSafe(): number {
  return readCoins();
}
