// Minimal shared UI state (avoids circular imports between ui/menu/telegram/input).

export type Ui = 'loading' | 'menu' | 'race' | 'paused' | 'finish';
export type RaceMode = 'sprint' | 'daily' | 'weekly' | 'challenge' | 'seed';

export const state: {
  ui: Ui;
  mapsOpen: boolean;
  garageOpen: boolean;
  hubOpen: boolean;
  photo: boolean;
  onboarding: boolean;
  raceMode: RaceMode;
  raceScope: string;
  raceSeed: number | null;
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
  raceScope: 'map:0',
  raceSeed: null,
  trackLength: 0,
  challenge: null,
  tutorialPending: false,
};
