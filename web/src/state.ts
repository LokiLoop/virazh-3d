// Minimal shared UI state (avoids circular imports between ui/menu/telegram/input).

export type Ui = 'loading' | 'menu' | 'race' | 'paused' | 'finish';
export type RaceMode = 'sprint' | 'daily' | 'weekly' | 'challenge' | 'seed' | 'event';

export const state: {
  ui: Ui;
  mapsOpen: boolean;
  garageOpen: boolean;
  hubOpen: boolean;
  photo: boolean;
  onboarding: boolean;
  raceMode: RaceMode;
  /** Active daily event id (raceMode === 'event'). */
  raceEvent: string | null;
  raceScope: string;
  raceSeed: number | null;
  /** Laps of the active race (fixed at start). */
  raceLaps: number;
  trackLength: number;
  /** Decoded challenge being raced (target time + ghost samples). */
  challenge: { code: string; map: number; seed: number | null; time: number; ghost: [number, number, number, number][] } | null;
  tutorialPending: boolean;
} = {
  ui: 'loading',
  mapsOpen: false,
  garageOpen: false,
  hubOpen: false,
  photo: false,
  onboarding: false,
  raceMode: 'sprint',
  raceEvent: null,
  raceScope: 'map:0',
  raceSeed: null,
  raceLaps: 1,
  trackLength: 0,
  challenge: null,
  tutorialPending: false,
};
