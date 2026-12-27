# Архитектура

Игра — статический сайт: Rust-ядро компилируется в WASM (wgpu 31 / WebGL2), фронтенд на TypeScript/Vite отвечает за DOM, ввод, Telegram Mini App и WebAudio. Логика гонки, сцены, настройки, ассет-парсеры и микшер живут в Rust; браузерные API — в TS.

```
web/src/*.ts  ──►  crates/wasm (wasm-bindgen, 23 экспорта)
                        │
                        ▼
                   crates/game  ──► crates/plugins ──► crates/audio ──► crates/core
                        │                │                                ▲
                        ├──► crates/render ──► crates/assets (VCAR/VPROP) │
                        ├──► crates/sim (трасса, физика, гонка) ───────────┘
                        └──► crates/core (Settings, SceneManager)
```

## Rust-воркспейс (`Cargo.toml`)

| Крейт | Файлы | Ответственность |
| --- | --- | --- |
| `virazh-sim` | `race.rs`, `theme.rs`, `track.rs` | симуляция заезда: машины, физика, трамплины, соперники, монеты, события `EventKind`, сектора; темы и генерация трасс. 18 тестов. Не изменялся при рефакторинге (эталон). |
| `virazh-core` | `config.rs`, `scene.rs` | `Settings { music, sfx, muted, music_vol, sfx_vol }` (громкости 0–100) с толерантным JSON (`to_json`/`from_json`, значения зажимаются в диапазон); `Screen { Menu, Race, Paused, Finish }` и `SceneManager` с допустимыми переходами (`enter_menu`, `start_race`, `pause`, `resume`, `finish`, `in_race`, `race_live`). 3 теста. |
| `virazh-assets` | `vcar.rs`, `vprop.rs`, `lib.rs` | `Vertex` (+`STRIDE`), парсер машин `.vcar` (`parse_vcar` → `CarData`/`CarPart`), библиотека окружения `.vprop` (`PropLib`, `PropModel`, `with_model`). Раньше жили в `crates/render`. 6 тестов. |
| `virazh-audio` | `lib.rs` | `Mixer`: маппинг `EventKind` → cue, UI-cue, состояние двигателя (`set_engine(speed_kmh, nitro, on)`), `drain_json()` → `{cues:[{id,gain,pitch}], engine:{on,rpm,gain,nitro}, music, sfx, muted}`. При `muted`, `sfx=false` или `sfx_vol=0` cue не ставятся и двигатель выключен. 4 теста. |
| `virazh-plugins` | `lib.rs` | `Plugin` (`id`, `on_event`, `on_frame`, `audio`, `audio_ref`), `FrameInfo { dt, screen, speed_kmh, nitro, active }`, `AudioPlugin`, `PluginHost` (регистрация, раздача событий/кадра, доступ к микшеру, `drain_audio_json`, настройки). 3 теста. |
| `virazh-game` | `lib.rs`, `fx.rs` | Состояние игры и склейка: `screens: SceneManager`, `plugins: PluginHost`; `frame`, `fast_forward`, `hud_json`, события; мост настроек/аудио/плагинов (`set_settings(json)`, `settings_json`, `audio_json`, `audio_cue`, `plugins_json`). |
| `virazh-render` | `lib.rs`, `mesh.rs`, `shaders.wgsl` и др. | wgpu-рендерер: PBR-машины, трасса, окружение, постобработка. Реэкспортирует `Vertex` из `virazh-assets`. |
| `virazh-wasm` | `lib.rs` | Экспорты wasm-bindgen: `init`, `frame`, `fast_forward`, `resize`, `set_input`, `start_race`, `pause`, `resume`, `to_menu`, `hud_json`, `events_json`, `info`, `dbg_json`, `load_car`, `load_props`, `select_map`, `maps_json`, `map_shape_json`, `set_lineup`, `audio_json`, `audio_cue`, `set_settings`, `settings_json`, `plugins_json`. |

Сборка WASM: nightly `2026-11-08`, `build-std`, `panic=immediate-abort`, `-Z location-detail=none`, профиль release `opt-level="z"`, LTO. Бинарь ~1.93 МБ raw / ~795 КБ gzip.

## Поток кадра

1. `main.ts` (`requestAnimationFrame`) при `state.ui === 'race'` вызывает `computeInput()` → `wasmFrame(dt)`; в остальных экранах — только `wasmFrame(dt)`.
2. `frame` в `virazh-game` обновляет симуляцию, `screens`, шлёт `FrameInfo` во все плагины (`AudioPlugin` → `Mixer::set_engine`), события гонки (`EventKind`) — в `PluginHost::on_event`.
3. `flushAudio()` забирает `audio_json()` и применяет: mp3-cue из `web/public/assets/audio/` через WebAudio `AudioBufferSourceNode`, синтезированный двигатель (sawtooth + square → lowpass → gain), музыкальную петлю `<audio loop>`.
4. `main.ts` читает `hud_json()`/`events_json()`, `ui.ts` обновляет HUD, тосты, сплиты, финиш; `handleEvent` дублирует события в звуке не сам — звук идёт из Rust-микшера.

## Сцены и настройки

- `SceneManager` — единственный источник правды о текущем экране; TS-зеркало `state.ui` (`loading | menu | race | paused | finish`) синхронизируется вызовами `setUi`.
- `Settings` хранится в `localStorage['virazh3d.audio']`, при загрузке отправляется в WASM (`set_settings`); mute-кнопки `#btn-sound` / `#btn-sound-pause` и ползунки `#vol-music` / `#vol-sfx` в панели паузы синхронизируются с WASM и WebAudio (общий mute-гейт, шина SFX `0.9 × sfx_vol/100`, музыка `0.42 × music_vol/100`).
- Плагины: `PluginHost::new()` регистрирует `AudioPlugin`; `plugins_json()` возвращает JSON-массив id зарегистрированных плагинов (`["audio"]`), доступен через `window.__virazh.plugins()` — точка расширения для будущих плагинов.

## Форматы ассетов

| Ассет | Формат | Где |
| --- | --- | --- |
| Машины | `.vcar` v2 (меши + материал, квантизация) + basecolor/detail `.webp` | `web/public/assets/cars/` |
| Окружение | `.vprop` (вершины `pos/normal/color/uv(material,roughness)/kind`) | `web/public/assets/sculta/props.bin` |
| Трасса/карта | `map_shape_json`, `maps_json` (длина, половина, трамплины, полилиния) | генерируется в `virazh-sim` |
| Звук | `manifest.json` + `music.mp3` + 22 cue `.mp3` (mono, 64–80 kbps, 2.0 МБ) | `web/public/assets/audio/` |

Звуковые файлы собраны `scripts/build_audio.py` из предоставленных пользователем OBB/APK Asphalt 8 (в репозиторий исходные архивы не входят). Маппинг cue — в `crates/audio/src/lib.rs` и `scripts/build_audio.py` (таблицы совпадают по id).

## TypeScript-модули (`web/src/`)

| Модуль | Ответственность |
| --- | --- |
| `api.ts` | Типизированные обёртки 23 WASM-экспортов и DTO (`Hud`, `GameEvent`, `MapInfo`, `MapShape`, `CarManifest`…). |
| `storage.ts` | `localStorage`: рекорды по картам, монеты, выбранная карта/машина, аудио-настройки (толерантное чтение). |
| `dom.ts` | `$`, `canvas`, `el` (включая кнопки звука), `isTouch`, `fmtTime`, хелперы `setText/toggle/show/hide`. |
| `state.ts` | Разделяемое состояние UI: `{ ui, mapsOpen }`. |
| `telegram.ts` | Интеграция Telegram WebApp: `tg`, `inTelegram`, `syncView`, BackButton, `setupTelegram({applyResize,onBack,onDeactivate})`. |
| `audio.ts` | WebAudio-бэкенд: загрузка `manifest.json` и mp3, пул буферов, движок, музыка, `flushAudio`, `uiCue`, `toggleSound/setMuted/setVolume`, ползунки громкости, `audioDebug`. |
| `input.ts` | Клавиатура, тач-руление, кнопки нитро/дрифт; `computeInput`, `clearInputs`, `initInput`. |
| `minimap.ts` | Загрузка формы трассы, отрисовка миникарты на canvas, размеры. |
| `menu.ts` | Меню карт и гараж: `initMaps`, `applyMap`, `openMaps/closeMaps`, `renderBest`, `loadCars`, выбор машины, BackButton. |
| `ui.ts` | Экраны и игровой поток: `setUi`, `startRace/toMenu/pauseRace/resumeRace`, `handleEscape`, `updateHud`, `handleEvent`, финиш и сплиты. |
| `main.ts` | Загрузка (`boot`), `applyResize`, главный цикл, Telegram, `window.__virazh` (отладочный/тестовый API). |
| `style.css` | Стили интерфейса, адаптив, `prefers-reduced-motion`, кнопки звука. |

`window.__virazh` сохраняет исходный набор методов (`ready, stats, hud, events, dbg, start, toMenu, pause, resume, setInput, frame, fastForward, best, splits, maps, map, minimap, selectMap, openMaps, closeMaps, rampMarks, layout, cars, selectedCar, carLoaded, info`) и добавляет `audio()`, `setSound(muted)`, `uiCue(name)`, `plugins()`, `settings()`.

## Проверка

- `cargo test -p virazh-sim -p virazh-core -p virazh-assets -p virazh-audio -p virazh-plugins` — 34 теста.
- `cargo check -p virazh-render --target wasm32-unknown-unknown` — без предупреждений.
- `cd web && npx tsc --noEmit && npm run build`.
- Браузерные сценарии Playwright (Chromium + SwiftShader): мобильный 784×360 DPR2 touch и десктоп 1280×720 — все 11 трасс, HUD/оверлеи, гараж, карты, пауза, финиш; отдельные сценарии — звук/громкости (`audio()`, `settings()`, `plugins()`, кнопки звука, ползунки, localStorage, персистентность `music_vol`/`sfx_vol`, countdown/engine cue в гонке).

## Зависимости

- Rust: `wgpu 31.0.1`, `wasm-bindgen 0.2`, `wasm-bindgen-futures`, `js-sys`, `web-sys`, `bytemuck`, `glam 0.34`. Тулчейн `nightly-2026-11-08` + `wasm32-unknown-unknown` + `rust-src`, `wasm-pack`.
- Web: Node 22, `vite ^6`, `typescript ^5.6`. Playwright — только для локальных проверок (в `package.json` не входит).
- Python-скрипты ассетов: стандартная библиотека + `ffmpeg` (аудио) + CLI Sculta (окружение).

## Что требует доработки

- Отдельной панели настроек в меню нет: mute-кнопка в меню/паузе, громкость музыки и эффектов — ползунки в паузе.
- Покупка машин за монеты: цены в гараже отображаются («N МОНЕТ» / «СТАРТ»), но списания и блокировки недоступных моделей нет — все 26 машин доступны сразу, как в исходной игре.
- Новые плагины помимо `AudioPlugin` (например, телеметрия/ачивки) — API готов, потребителей нет.
- PWA/офлайн-режим и standalone-сборка вне Telegram.
- Проприетарные ассеты Asphalt 8 (`.vxvs`, 3D-модели, трассы) не интегрированы — закрытый формат, несовместимый с VCAR и процедурными трассами.
