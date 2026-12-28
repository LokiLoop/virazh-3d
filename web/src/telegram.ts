// Telegram Mini App integration: fullscreen, orientation lock, safe-area events, BackButton.

type TgInsets = { top: number; bottom: number; left: number; right: number };
type TgWebApp = {
  initData?: string;
  version?: string;
  isFullscreen?: boolean;
  isActive?: boolean;
  isOrientationLocked?: boolean;
  safeAreaInset?: TgInsets;
  contentSafeAreaInset?: TgInsets;
  ready(): void;
  expand(): void;
  requestFullscreen?(): void;
  lockOrientation?(): void;
  disableVerticalSwipes?(): void;
  setHeaderColor?(c: string): void;
  setBackgroundColor?(c: string): void;
  setBottomBarColor?(c: string): void;
  isVersionAtLeast?(v: string): boolean;
  onEvent?(e: string, cb: (p?: unknown) => void): void;
  BackButton?: { show(): void; hide(): void; onClick(cb: () => void): void };
};

export const tg = (window as unknown as { Telegram?: { WebApp?: TgWebApp } }).Telegram?.WebApp;
export const inTelegram = !!tg && !!tg.initData;

// Signal readiness as early as possible: before WASM, assets and DOM work.
if (inTelegram && tg) {
  try {
    tg.ready();
    tg.expand();
    tg.disableVerticalSwipes?.();
    tg.setHeaderColor?.('#07040f');
    tg.setBackgroundColor?.('#07040f');
    tg.setBottomBarColor?.('#07040f');
  } catch (e) {
    console.warn('tg early init:', e);
  }
}

export type TgHandlers = {
  applyResize: () => void;
  onBack: () => void;
  onDeactivate: () => void;
};

// Logical orientation is always landscape: if the viewport itself is portrait, rotate #app 90deg.
export function syncView() {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const rotated = vw < vh;
  document.body.classList.toggle('force-land', rotated);
  const lw = rotated ? vh : vw;
  const lh = rotated ? vw : vh;
  const short = lh < 560;
  document.body.classList.toggle('land-short', short);
  document.body.classList.toggle('land-wide', short && lw >= 640);
}

export const setBackVisible = (show: boolean) => {
  if (!inTelegram || !tg?.BackButton) return;
  if (show) tg.BackButton.show();
  else tg.BackButton.hide();
};

export function setupTelegram(h: TgHandlers) {
  if (!inTelegram || !tg) return;
  const bg = '#07040f';
  try {
    tg.ready();
    tg.expand();
  } catch (e) {
    console.warn('tg init:', e);
  }

  let fsUnsupported = !(tg.isVersionAtLeast?.('8.0') ?? false) || !tg.requestFullscreen;
  let fsPending = false;
  const tryFullscreen = () => {
    if (fsUnsupported || !tg?.requestFullscreen || tg.isFullscreen || fsPending || document.hidden) return;
    fsPending = true;
    try {
      tg.requestFullscreen();
    } catch {
      fsPending = false;
    }
    window.setTimeout(() => {
      fsPending = false;
    }, 700);
  };
  // Telegram can only lock the current mode; in portrait the CSS rotation keeps the game landscape.
  const lockScreen = () => {
    if (tg.isOrientationLocked) return;
    try {
      tg.lockOrientation?.();
    } catch {
      /* ignore */
    }
  };

  tg.onEvent?.('fullscreenFailed', (p) => {
    fsPending = false;
    if ((p as { error?: string } | undefined)?.error === 'UNSUPPORTED') fsUnsupported = true;
  });
  tg.onEvent?.('fullscreenChanged', () => {
    fsPending = false;
    if (tg.isFullscreen) {
      lockScreen();
      h.applyResize();
    } else if (!document.hidden && tg.isActive !== false) {
      window.setTimeout(tryFullscreen, 120);
    }
  });
  tg.onEvent?.('safeAreaChanged', () => h.applyResize());
  tg.onEvent?.('contentSafeAreaChanged', () => h.applyResize());
  tg.onEvent?.('viewportChanged', (p) => {
    if ((p as { isStateStable?: boolean } | undefined)?.isStateStable) h.applyResize();
  });
  tg.onEvent?.('activated', () => {
    fsPending = false;
    tryFullscreen();
    lockScreen();
    h.applyResize();
  });
  tg.onEvent?.('deactivated', () => {
    h.onDeactivate();
  });
  tg.onEvent?.('themeChanged', () => {
    try {
      tg.setHeaderColor?.(bg);
      tg.setBackgroundColor?.(bg);
      tg.setBottomBarColor?.(bg);
    } catch {
      /* ignore */
    }
  });
  tg.BackButton?.onClick(() => h.onBack());

  tryFullscreen();
  lockScreen();
  window.addEventListener(
    'pointerdown',
    () => {
      tryFullscreen();
      lockScreen();
    },
    { capture: true, once: true },
  );
  // Some iOS clients ignore requestFullscreen() without events — poll isFullscreen.
  window.setInterval(() => {
    if (document.hidden || tg.isActive === false || tg.isFullscreen) return;
    tryFullscreen();
  }, 2500);
}
