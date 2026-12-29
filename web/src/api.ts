// Typed wrappers around the Rust/WASM exports and shared DTOs.

import init, {
  init as startGame,
  frame as wasmFrame,
  fast_forward as wasmFastForward,
  resize as wasmResize,
  set_input as wasmSetInput,
  set_laps as wasmSetLaps,
  set_difficulty as wasmSetDifficulty,
  start_race as wasmStartRace,
  finish_now as wasmFinishNow,
  elimination_tick as wasmEliminationTick,
  pause as wasmPause,
  resume as wasmResume,
  to_menu as wasmToMenu,
  hud_json as wasmHudJson,
  events_json as wasmEventsJson,
  info as wasmInfo,
  dbg_json as wasmDbgJson,
  load_car as wasmLoadCar,
  load_props as wasmLoadProps,
  load_textures as wasmLoadTextures,
  set_lineup as wasmSetLineup,
  select_map as wasmSelectMap,
  maps_json as wasmMapsJson,
  map_shape_json as wasmMapShapeJson,
  track_shape_json as wasmTrackShapeJson,
  select_seed_track as wasmSelectSeedTrack,
  seed_info_json as wasmSeedInfoJson,
  set_ghost as wasmSetGhost,
  set_fx as wasmSetFx,
  set_quality as wasmSetQuality,
  set_hd as wasmSetHd,
  set_neon as wasmSetNeon,
  audio_json as wasmAudioJson,
  audio_cue as wasmAudioCue,
  set_settings as wasmSetSettings,
  settings_json as wasmSettingsJson,
  plugins_json as wasmPluginsJson,
  set_tuning as wasmSetTuning,
  set_paint as wasmSetPaint,
  set_rim as wasmSetRim,
  set_showroom as wasmSetShowroom,
} from './wasm/virazh.js';

export {
  init,
  startGame,
  wasmFrame,
  wasmFastForward,
  wasmResize,
  wasmSetInput,
  wasmSetLaps,
  wasmSetDifficulty,
  wasmStartRace,
  wasmFinishNow,
  wasmEliminationTick,
  wasmPause,
  wasmResume,
  wasmToMenu,
  wasmHudJson,
  wasmEventsJson,
  wasmInfo,
  wasmDbgJson,
  wasmLoadCar,
  wasmLoadProps,
  wasmLoadTextures,
  wasmSetLineup,
  wasmSelectMap,
  wasmMapsJson,
  wasmMapShapeJson,
  wasmTrackShapeJson,
  wasmSelectSeedTrack,
  wasmSeedInfoJson,
  wasmSetGhost,
  wasmSetFx,
  wasmSetQuality,
  wasmSetHd,
  wasmSetNeon,
  wasmAudioJson,
  wasmAudioCue,
  wasmSetSettings,
  wasmSettingsJson,
  wasmPluginsJson,
  wasmSetTuning,
  wasmSetPaint,
  wasmSetRim,
  wasmSetShowroom,
};

export type Hud = {
  scene: 'menu' | 'race';
  paused?: boolean;
  phase?: 'countdown' | 'racing' | 'finished';
  speed?: number;
  nitro?: number;
  nitroActive?: boolean;
  nitroPerfect?: boolean;
  nitroStage?: number;
  drift?: boolean;
  place?: number;
  total?: number;
  progress?: number;
  lap?: number;
  laps?: number;
  time?: number;
  coins?: number;
  countdown?: number;
  finishPlace?: number;
  finishTime?: number;
  wreck?: boolean;
  wrongWay?: boolean;
  wrongIn?: number;
  damage?: number;
  nearMisses?: number;
  invuln?: number;
  s?: number;
  d?: number;
  heading?: number;
  rivals?: [number, number][];
  hasGhost?: boolean;
  ghostDelta?: number;
  scrape?: boolean;
  hitstop?: number;
  driftTime?: number;
  driftTotal?: number;
  driftBest?: number;
  perfectNitros?: number;
  takedowns?: number;
  knockouts?: number;
  smashes?: number;
  difficulty?: string;
  elimAi?: number;
  playerOut?: boolean;
};

export type MapShape = { id: number; length: number; half: number; pts: number[] };
export type GameEvent = { k: string; v: number };
export type MapInfo = { id: number; name: string; tagline: string; length: number; biome: string; accent: string };
export type CarStats = { speed: number; accel: number; handling: number; nitro: number };
export type CarInfo = {
  id: string;
  key: number;
  name: string;
  class: string;
  price: number;
  stats: CarStats;
  blurb: string;
  model: string;
  tex: string;
  detail?: string | null;
};
export type BaseInfo = { id: string; name: string; tagline: string; accent: string; cars: CarInfo[] };
export type CarManifest = { bases: BaseInfo[] };

export type SeedInfo = MapInfo & { id: number };
