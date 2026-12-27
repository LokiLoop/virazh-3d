// Minimal shared UI state (avoids circular imports between ui/menu/telegram/input).

export type Ui = 'loading' | 'menu' | 'race' | 'paused' | 'finish';

export const state: { ui: Ui; mapsOpen: boolean; garageOpen: boolean } = {
  ui: 'loading',
  mapsOpen: false,
  garageOpen: false,
};
