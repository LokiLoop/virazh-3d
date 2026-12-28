# Архитектура

Игра — статический сайт: Rust-ядро компилируется в WASM (wgpu 31 / WebGL2), фронтенд на TypeScript/Vite отвечает за DOM, ввод, Telegram Mini App и WebAudio. Логика гонки, сцены, настройки, ассет-парсеры и микшер живут в Rust; браузерные API — в TS.

```
web/src/*.ts  ──►  crates/wasm (wasm-bindgen, 36 экспортов)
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
| `virazh-sim` | `race.rs`, `theme.rs`, `track.rs` | симуляция заезда: машины, физика A8 (`set_input(steer, nitro, brake)`: тормоз, удержание тормоза на месте >0.45 с — задний ход до −12 м/с с инвертированным рулём `travel_dir`, дрифт = тап тормоза при руле на скорости >22 м/с (выход повторным тапом или выравниванием >0.16 с, заряд нитро 0.12/с после 0.15 с, `DRIFT_TURN_K = 1.5`, `DRIFT_DECEL = 1.8`), нитро 3 стадии с perfect-нитро в sweet spot ≥70% (в т.ч. при стеке), руль `STEER_RATE = 2.2` с кривой скорости (полный отклик с 12 м/с, taper до 0.72 к `NITRO_VMAX = 83`), нокдаун в нитро `EventKind::Takedown`, столкновение — 5–15% урона по скорости с кулдауном 0.8 с, авария только при уроне >100%, авторемонт +5% каждые 2 с без столкновений и не во время wrong-way, респавн 1.5 с), свободный курс игрока (`heading` относительно касательной трассы: без руля мировая траектория прямая, руль вращает кузов `STEER_RATE = 2.2` рад/с с ограничением по скорости, радиус ~v/2.2; удар соперника добавляет боковое скольжение `player_vd` с затуханием 2.6/с без поворота курса; отбойник: предел `|d| ≤ half − 0.12 − (1.02·|cos h| + 2.22·|sin h|)` учитывает колёса и кузов и не даёт выйти за асфальт; скольжение вдоль барьера без разворота (`heading` доворачивается к ближайшей продольной оси трассы `WALL_ALIGN_RATE = 3.0`, знак курса не меняется), сильный удар (первый контакт) теряет `impact·WALL_HIT_SPEED_LOSS` + малый отскок внутрь (`WALL_REBOUND_K = 0.12`, максимум 2 м/с) и сбрасывает нитро при `impact > NITRO_BREAK_IMPACT = 10`, скрап `WALL_SCRAPE_DECEL = 4.5` м/с²; интегрирование `ds = v·cos(h)·dt / max(1 − k·d, 0.35)`, `heading ← wrap(h − k_mid·ds)`; wrong-way при потоке `v·cos(h) < −2 м/с` (вперёд против трассы или задний ход) даёт `EventKind::WrongWay`, баннер и таймер 10 с, затем `respawn(20, reset_damage=false)`), соперники, монеты, события `EventKind`, сектора; 23 трассы (`MAP_COUNT`) и темы (`Theme::preset(id) = id % 23`, 12 новых карт id 11–22) плюс детерминированные трассы сообщества `Track::from_seed(seed)` (16 секторов, имена/слоганы из палитр по хешу сида); hit-stop (`Race::hitstop`, жёсткий удар/авария), событие `EventKind::Scrape`, статистика заезда `drift_total/drift_best/perfect_nitros/scraping()`, призраки (`set_ghost`, `ghostDelta` — отставание/опережение от призрака), `reduce_shake`; события-режимы: `finish_now()` (досрочный финиш по таймеру) и `elimination_tick()` (тик «на выживание»: снимает последнего соперника, возвращает 0/1/2/3, поля `eliminated_ai`/`player_out`). 41 тест. |
| `virazh-core` | `config.rs`, `scene.rs` | `Settings { music, sfx, muted, music_vol, sfx_vol }` (громкости 0–100) с толерантным JSON (`to_json`/`from_json`, значения зажимаются в диапазон); `Screen { Menu, Race, Paused, Finish }` и `SceneManager` с допустимыми переходами (`enter_menu`, `start_race`, `pause`, `resume`, `finish`, `in_race`, `race_live`). 3 теста. |
| `virazh-assets` | `vcar.rs`, `vprop.rs`, `lib.rs` | `Vertex` (+`STRIDE`), парсер машин `.vcar` (`parse_vcar` → `CarData`/`CarPart`, `CarData::ground_lift()` — подъём до самой низкой точки колёс/кузова, `CarData::wheel_radius()`), библиотека окружения `.vprop` (`PropLib`, `PropModel`, `with_model`). 7 тестов. |
| `virazh-audio` | `lib.rs` | `Mixer`: маппинг `EventKind` → cue, UI-cue, состояние двигателя (`set_engine(speed_kmh, nitro, on)`), `drain_json()` → `{cues:[{id,gain,pitch}], engine:{on,rpm,gain,nitro}, music, sfx, muted}`. При `muted`, `sfx=false` или `sfx_vol=0` cue не ставятся и двигатель выключен. 4 теста. |
| `virazh-plugins` | `lib.rs` | `Plugin` (`id`, `on_event`, `on_frame`, `audio`, `audio_ref`), `FrameInfo { dt, screen, speed_kmh, nitro, active }`, `AudioPlugin`, `PluginHost` (регистрация, раздача событий/кадра, доступ к микшеру, `drain_audio_json`, настройки). 3 теста. |
| `virazh-game` | `lib.rs`, `fx.rs` | Состояние игры и склейка: `screens: SceneManager`, `plugins: PluginHost`; `frame`, `fast_forward`, `hud_json`, события; мост настроек/аудио/плагинов (`set_settings(json)`, `settings_json`, `audio_json`, `audio_cue`, `plugins_json`). |
| `virazh-render` | `lib.rs`, `mesh.rs`, `shaders.wgsl` и др. | wgpu-рендерер: HDR-сцена + shadow map + PBR-материалы с процедурными микротекстурами, PBR-машины, трасса, окружение, постобработка (bloom, ACES, FXAA). Реэкспортирует `Vertex` из `virazh-assets`. |
| `virazh-wasm` | `lib.rs` | Экспорты wasm-bindgen (36): `frame`, `fast_forward`, `resize`, `set_input`, `start_race`, `finish_now`, `elimination_tick`, `pause`, `resume`, `to_menu`, `hud_json`, `events_json`, `info`, `dbg_json`, `load_car`, `load_props`, `select_map`, `select_seed_track`, `seed_info_json`, `track_shape_json`, `maps_json`, `map_shape_json`, `set_lineup`, `set_tuning`, `set_paint`, `set_rim`, `set_showroom`, `set_neon`, `set_fx`, `set_quality`, `set_ghost`, `audio_json`, `audio_cue`, `set_settings`, `settings_json`, `plugins_json`. |

Сборка WASM: nightly `2026-11-08`, `build-std`, `panic=immediate-abort`, `-Z location-detail=none`, профиль release `opt-level="z"`, LTO. Бинарь 2 051.15 КБ raw / 842.13 КБ gzip; JS 148.02 КБ / 48.65 КБ gzip; CSS 74.41 КБ / 14.95 КБ gzip; HTML 20.26 КБ / 5.38 КБ gzip (`dist` ≈ 62 МБ статики, грузится лениво).

## Поток кадра

1. `main.ts` (`requestAnimationFrame`) при `state.ui === 'race'` вызывает `computeInput()` → `wasmFrame(dt)` → `tickRaceEvent(hud)` (таймеры/элиминация событий, при срабатывании HUD перечитывается); в остальных экранах — только `wasmFrame(dt)`.
2. `frame` в `virazh-game` обновляет симуляцию, `screens`, шлёт `FrameInfo` во все плагины (`AudioPlugin` → `Mixer::set_engine`), события гонки (`EventKind`) — в `PluginHost::on_event`.
3. `flushAudio()` забирает `audio_json()` и применяет: mp3-cue из `web/public/assets/audio/` через WebAudio `AudioBufferSourceNode`, синтезированный двигатель (sawtooth + square → lowpass → gain), музыку через один `HTMLAudioElement` (плейлист, не WebAudio-буферы — экономия памяти в Mini App).
4. `main.ts` читает `hud_json()`/`events_json()`, `ui.ts` обновляет HUD, тосты, сплиты, финиш; `handleEvent` дублирует события в звуке не сам — звук идёт из Rust-микшера.

## Трассы и процедурный мир

- `track.rs`: у каждой из 23 карт собственный замкнутый набор контрольных точек; centripetal Catmull-Rom (`alpha=0.5`, 32 сэмпла на сегмент) → равномерный ресемпл на 512 точек → 128 проходов 3-tap сглаживания → равномерный arc-length LUT на 2048 точек (C1-интерполяция Catmull-Rom, без 4-метровых изломов) → масштаб периметра под спеку длины. `Frame { pos, tangent, right, up, bank, curvature }`; высота/наклон — аналитические периодические функции `s`. Тесты: ортонормированность кадра, минимальный радиус > 11 м, зазор несоседних участков > 30 м (при дуге ≥ 400 м), попарная RMS-различимость планировок > 12 м.
- `mesh.rs` (`build_world`, ~3800 строк): дорога 1 м × 4 колонки на `ROAD_SURFACE_LIFT = 0.02` над рамой трассы (шейдер рисует полосы, обочину, лужи, финишную клетку); машины в `game` ставятся на ту же высоту и дополнительно поднимаются на `CarGpu::lift` (`CarData::ground_lift()`), колёса крутятся по `wheel_r`, полки/естественные откосы с профилями (city 13 / land 17 / natural 13 точек) и `shelf_cap = 0.80/|curv·side| − ROAD_HALF` (внутренняя сторона крутого поворота складывается в вертикальную стену, а не налезает на дорогу), отбойники с двумя балками/стойками/отражателями (шаг 3.0 м, front+top балки; при `th.night > 0.35` — эмиссивная LED-полоса по верху верхней балки, kind 1.0), трибуна на старте, шевроны перед поворотами (|curv|>0.0105, дебаунс 42 м), фонари и PBR-декор; для id 11–22 — процедурные лендмарки (шале Альп, Саграда Фамилия, Китайская стена, Burj-кластер Дубая, ракета Ariane и форт, гейзеры и ледяные шпили Исландии, Биг-Бен и London Eye, тоннели/яхты/дворец Монако, неон Невады, авианосец и вантовый мост Сан-Диего, кампанила/Дворец Дожей/гондолы/мост Венеции, Tokyo Tower и тории).
- Производительность: `build_world` всех 23 карт в native release — 3.29M вершин / 3.49M треугольников, 176 мс суммарно; диапазон 101k–199k вершин и 4–15 мс на трассу (худшая «Китайская стена»: 198,898 верт / 220,602 tris); в WASM строится одна выбранная трасса и кэшируется (`Game::select_track`). Indexed-примитивы (`vtx`/`tri_i`/`quad_i`): пальмы 386→117 верт, сосны/ели — fan'ы 8 сторон × 5 ярусов, блобы 16 верт, `soft_box` для кораллов, great_wall seg 6, эмбанкменты шаг 2.5 м, фонари/отражатели quad'ами; регрессия — `crates/render/tests/world.rs` (`verts < 260k`, `tris < 300k`).

## Рендер

- `Renderer::new` определяет возможности адаптера: `Rgba16Float` как HDR-таргет сцены/bloom при наличии `RENDER_ATTACHMENT|TEXTURE_BINDING` (иначе LDR `surface_fmt.add_srgb_suffix()` и `Rgba8Unorm` для bloom, sRGB-кодирование в `fs_post`), тени — при `DownlevelFlags::COMPARISON_SAMPLERS`; в `info()` пишется `| hdr <bool> shadow <bool>`.
- Пассы кадра: shadow (только при сдвиге центра на 16 м или каждый 3-й кадр; `vs_shadow` отбрасывает дорогу/море/тени/билборды/стекло/эмиссию) → sky → world (сцена) → модели машин → спрайты → bright/bloom (3 уровня, порог 0.78) → post (ACES, S-curve, насыщенность, виньетка, хром. аберрация, анаморфный блик и лучи от солнца) → FXAA 3.11 + зерно. В LDR-режиме FXAA получает уже sRGB-кадр, в HDR — кодирует `fs_post`.
- Тени: ортопроекция ±120 м (`SHADOW_RADIUS`), центр на 48 м впереди камеры по снупу 16 м, глубина 1..360 м, `textureSampleCompare` 3×3 PCF с bias 0.0015 и краевым затуханием 5% UV; `shadow_par = [enabled, 1/2048, bias, 0.86]`.
- `make_detail_textures` генерирует две 256×256 RGBA8-текстуры с мип-цепочкой: `micro_tex` (нормаль rg, каверна b, пористость/шум a) и `noise_tex` (4 канала fbm/ridge). Сэмплирование — `textureSampleLevel(..., detail_lod(uv))`, `detail_lod = clamp(8 + 0.5*log2(max(|dFdx uv|², |dFdy uv|²)), 0, 8)`; bump-нормали через `perturb(n, d, k)` в world-space.
- Материалы (`shaders.wgsl`): `road_shade`, `sea_shade`, `building_shade`, `terrain_shade`, `rock_shade`, `foliage_shade`, `prop_pbr`; везде `vis` ослабляет и солнце, и hemi-свет (`mix(0.36..0.50, 1.0, vis)`), чтобы тени читались и в снежных/ярких биомах.
- `mesh.rs`: kind-коды вершин: road -1, sea -2, building -3, shadow -4, billboard -5, terrain -6, rock -7, foliage -8, prop -9, glass -10, emit -11. Для обычных вершин `0..1` — доля эмиссии (статичная, ×1.85), `> 1` (kind 2.0) — LED-полосы отбойников: к эмиссии добавляются «дыхание» и бегущий блик (`fs_world`).

## Сцены и настройки

- `SceneManager` — единственный источник правды о текущем экране; TS-зеркало `state.ui` (`loading | menu | race | paused | finish`) синхронизируется вызовами `setUi`. Оверлеи `state.mapsOpen`, `state.garageOpen` — только TS.
- `Settings` хранится в `localStorage['virazh3d.audio']`, при загрузке отправляется в WASM (`set_settings`); mute-кнопки `#pl-mute` (меню-плеер) / `#btn-sound-pause` (пауза) и ползунки `#vol-music` / `#vol-sfx` в паузе синхронизируются с WASM и WebAudio (общий mute-гейт, шина SFX `0.9 × sfx_vol/100`, музыка `0.42 × music_vol/100`).
- Аудио-разблокировка: `unlockAudio(autoPlay)` вызывается из capture-обработчиков `pointerdown`/`keydown`; `autoPlay = !fromPlayer(e)` — тап по `#player` разблокирует WebAudio без запуска/переключения музыки, чтобы клик по `#pl-toggle` не конфликтовал с автозапуском. Первый тап в любом другом месте меню запускает музыку.
- Плагины: `PluginHost::new()` регистрирует `AudioPlugin`; `plugins_json()` возвращает JSON-массив id зарегистрированных плагинов (`["audio"]`), доступен через `window.__virazh.plugins()`.

## Поток запуска и Telegram

1. `index.html` подключает `telegram-web-app.js` с `defer`; `telegram.ts` на верхнем уровне модуля вызывает `tg.ready()/expand()/disableVerticalSwipes()/setHeaderColor()/setBackgroundColor()` до тяжёлых загрузок; `setupTelegram(...)` дозаполняет обработчики без дублей.
2. `boot()`: WASM → `loadCars()` (только `manifest.json?v=4`) → ассет выбранной машины (`r9`/сохранённая) → `initGame` → `ready = true`. `audioBoot()` не блокирует меню.
3. После `ready`: `prefetchLineup()` (3 машины соперников через `requestIdleCallback`, таймаут 2200 мс), `prefetchBase()` (только пока открыт гараж) — в фоне; недостающие модели соперников рендерятся шаблоном `car_tpl` до догрузки. Музыкальный манифест тянется сразу, `.m4a` — по нажатию play.
4. До `ready` ~11 запросов / ~3.8 МБ: WASM (~1.9 МБ), JS/CSS, манифест, выбранная машина ~0.7–0.9 МБ (`.vcar` + `.webp`-атлас 1024²).

## Гараж, карты, плеер

- Гараж `#garage.garage-screen` — оверлей (z-index 28) поверх скрытого `#menu.garage-behind`: `.garage-wrap` → `.garage-head` (`#garage-kicker/#garage-title`), `.garage-bases` (4 чипа баз с бейджем `★ N` для закрытых), `.garage-body` (`.garage-models` + прозрачный центр 3D-шоурума + `.garage-info` с `#garage-name/#garage-class/#garage-pr/#garage-pr-delta/#garage-stats/#garage-blurb`, вкладками `#garage-tabs` и панелями `#garage-panes`). Вкладки: Performance (speed/accel/handling), Nitro, Tuning (brake), Paint, Rims, Neon. Апгрейды — `upgrades.ts`: 5 осей × 5 уровней, цены `BASE_COST * 1.55^lv`, книга в `localStorage['virazh3d.upgrades']`; `tunedCar()` отдаёт `CarTuning` (0.6..1.6) в `wasmSetTuning`, `tunedStats()` и `performanceRating()` питают UI. Шоурум: `wasmSetShowroom(preview)` при открытии/смене превью, `-1` при закрытии. Покупки за монеты включены: `carPrice()` (стартовая машина первой базы бесплатна), `owned` в `virazh3d.garage`, `buyOrSelect()`/`actionState()` (`owned/selected/buy/poor/locked`); коллекции заблокированы по звёздам (`progression.ts`: `BASE_STARS`, `baseUnlocked`, `driverStars`, `STAR_REWARDS`, `claimStarRewards`), закрытая база доступна только для просмотра. Выбор сохраняется в `virazh3d.car`, `applyLineup()` передаёт `wasmSetLineup(selected, 3 соперника)`. Прогрессия/таблицы — `PROGRESSION.md`.
- Карты `#maps` — 23 карточки, выбор сохраняется в `virazh3d.map`, рекорд по карте — `bestKey(id)`.
- Плеер `#player.player` внизу меню: `#pl-prev`, `#pl-toggle`, `#pl-next`, `.pl-info` (`#pl-title/#pl-artist`), `#pl-seek` (0..1000), `#pl-time` (`min-width: 9.5ch`), `#pl-mute`. Плейлист — `audio.ts`, один `HTMLAudioElement`, загрузка по одному треку, `playerState()` для отладки.
- Вёрстка `#menu`, `#garage`, `.maps-overlay` — `container-type: size`, размеры через `cqh/cqw` + `clamp()`, `@container` для компактных экранов (640×360, 784×360, 844×390, portrait `force-land`). Внутри `#app` нельзя использовать `vw/vh`/media orientation: при `force-land` `#app` повёрнут на 90°.

## Мета, призраки и онлайн

- Прогресс и челленджи — в `meta.ts` (localStorage), UI — в `hub.ts`. Ключи: `virazh3d.onboard`, `.tutorial`, `.options` (звук/качество/`reduce_shake`/`reduce_flash`), `.daily.<day>`, `.weekly.<week>`, `.events.<day>` (`{done, best}`), `.seedbest.seed:<n>`, `.board.<scope>`, `.ghost.<scope>` (`scope` = `map:<id>` / `daily:<day>` / `weekly:<week>` / `event:<id>:<day>` / `seed:<n>` / `challenge:<code>`), `.missions`, `.season`, `.shop`, `.neon`, `.community`, `.metrics`, `.owned`, `.starRewards`, `.auth`, `.lastReplay`.
- Призраки и реплеи: сэмплы `{t, x, z, speed}` (12.5 Гц) пишутся в rAF-цикле (`recordGhostSample`), в WASM уходят `set_ghost`; при финише `finishRun` считает награды/рекорды/миссии/XP, сохраняет призрак и код `c1.` (`encodeChallenge`/`decodeChallenge`, base64url, 81 сэмпл, лимит 600 с). Реплеи — JSON `{v, scope, mode, time, map, seed, samples}`.
- Сезон/миссии/магазин: `missionsToday` (3 миссии/день, ручной клейм), `seasonInfo` (6 тиров по XP), `SHOP_ITEMS` (8 позиций: краски/неон), `buyItemWithCoins` / `confirmStarsPurchase` (Stars подтверждает сервер).
- Сервер `server/worker.mjs` — fetch-хендлер без зависимостей (Cloudflare Worker-совместимый, но запускается и в Node для тестов): `POST /api/auth` (`validateInitData` HMAC-SHA256 по `BOT_TOKEN`-производному ключу), `POST /api/runs` (лучший результат по `scope`), `GET /api/leaderboard?scope=`, `POST /api/shop/invoice` (Telegram `createInvoiceLink` XTR, косметика), `POST /api/telegram/webhook` (`pre_checkout_query`/`successful_payment` + `/start startapp`), `GET /api/owned`, `GET /api/health`, `GET /api/config`. Тесты — `node --test server/worker.test.mjs` (9/9).
- Клиент `online.ts` включается `VITE_API_URL`; без него доски/призраки/приглашения локальные, шаринг вне Telegram копирует ссылку.

## Форматы ассетов

| Ассет | Формат | Где |
| --- | --- | --- |
| Машины | `.vcar` v2 (меши + материал, квантизация) + basecolor/detail `.webp` | `web/public/assets/cars/` (4 базы, 20 машин, 16 МБ) |
| Окружение | `.vprop` (вершины `pos/normal/color/uv(material,roughness)/kind`) | `web/public/assets/sculta/props.bin` (1.1 МБ) |
| Трасса/карта | `map_shape_json`, `maps_json` (длина, половина, полилиния) | генерируется в `virazh-sim` |
| Музыка | `manifest.json` `{tracks:[{id,title,artist,file}]}` + 37 `.m4a` AAC-LC 32 кГц 48 кбит/с | `web/public/assets/music/` (41 МБ) |
| SFX | `manifest.json` + 22 cue `.mp3` (mono, 64–80 kbps, 2.0 МБ) | `web/public/assets/audio/` |

- Машины (ключи 24–43): реальные GLB `supercar3d/supercar_3D_asssets` → `scripts/blender/prep_real_car.py` (Blender: авто-ориентация нормалей наружу, дроп oversized `black`-плоскостей, 6 частей body/glass/4 колеса, атлас 4×4×256 px, `(x,y,z) → (x,−z,y)` front +Z / left +X / up +Y, `--len 4.7`, колесо ≤1500 tris, итог ≤25000 tris) → `assets/cars-prep/*.npz` → `scripts/build_real_cars.py` (квантизованный `.vcar` v2 + `1024²` webp-атлас, `STOCK_PAINT` для f488/nine11, clearcoat только на primary paint, emissive bit3) → `web/public/assets/cars/<base>/` + `manifest.json`. Исходники `assets/cars-src-sc/`, `cars-prep/` в `.gitignore`, лицензии — `assets/car_licenses.json`, `web/public/assets/cars/CREDITS.md`.
- Музыка: `.mpc` (Musepack SV8) → `ffmpeg` AAC-LC 32 кГц 48 kbps `.m4a` `+faststart`; названия — из `ru_texts` (`STR_SONG_*`), для 11 треков без ключа артист из префикса файла, заголовок из имени. Скрипт `scripts/build_music.py`.
- Звук SFX собран `scripts/build_audio.py` из OBB/APK Asphalt 8 (в репозиторий исходники не входят). Маппинг cue — в `crates/audio/src/lib.rs` и `scripts/build_audio.py`.

## TypeScript-модули (`web/src/`)

| Модуль | Ответственность |
| --- | --- |
| `api.ts` | Типизированные обёртки WASM-экспортов (36) и DTO (`Hud`, `GameEvent`, `MapInfo`, `MapShape`, `CarManifest`…), включая `wasmSetTuning`/`wasmSetPaint`/`wasmSetRim`/`wasmSetShowroom`/`wasmFinishNow`/`wasmEliminationTick`. |
| `storage.ts` | `localStorage`: рекорды по картам (`virazh3d.best[.id]`), `starsForPlace` (3/2/1/0), монеты + `addCoins/spendCoins`, выбранная карта/машина, гараж `virazh3d.garage`, аудио-настройки, `readTilt`/`saveTilt` (`virazh3d.tilt`). |
| `dom.ts` | `$`, `canvas`, `el` (меню, гараж, карты, плеер, пауза), `isTouch`, `fmtTime`, хелперы `setText/toggle/show/hide`. |
| `state.ts` | Разделяемое состояние UI: `{ ui, mapsOpen, garageOpen }`. |
| `telegram.ts` | Интеграция Telegram WebApp: ранняя инициализация на верхнем уровне, `tg`, `inTelegram`, `telegramShareUrl`, `syncView`/`syncBackButton`, `setupTelegram({applyResize,onBack,onDeactivate})`. |
| `audio.ts` | WebAudio SFX/движок + плейлист на `HTMLAudioElement`: `audioBoot`, `flushAudio`, `uiCue`, `unlockAudio`, `playerToggle/Next/Prev/Seek`, `syncSoundUi`, `toggleSound/setMuted/setVolume`, `playerState`, `audioDebug`. |
| `input.ts` | Клавиатура (←/→, A/D — руль; Shift/↓/S — тормоз, тап при руле на скорости — вход/выход из дрифта, удержание на месте — задний ход; Space — нитро ×3 стадии; Esc/P — пауза), тач-руление, кнопки `#btn-brake`/`#btn-nitro`, акселерометр (`#btn-tilt` в паузе): проекция гравитации на логическую ось «вправо» `cosβ·sinγ·cosθ + sinβ·sinθ` (θ — приоритетно числовой legacy `window.orientation`, иначе `screen.orientation.angle`; для CSS `force-land` +90°), мёртвая зона 0.05, полный ход 0.38, сглаживание 0.28/событие, автокалибровка нейтрали при старте/возобновлении/смене ориентации, `DeviceOrientationEvent.requestPermission()` один раз на запрос (`requestTiltOnce` против дублей при старте/паузе/резюме), ручные клавиши/тач перекрывают наклон; `computeInput`, `clearInputs`, `initInput`, `prepareTilt`, `toggleTilt`, `tiltState` (поля `supported, enabled, pending, permission, angle, raw, zero, steer`). |
| `minimap.ts` | Загрузка формы трассы (`track_shape_json` / `map_shape_json`), отрисовка миникарты на canvas (до 256 точек), размеры. |
| `meta.ts` | Мета-слой целиком: настройки/качество (low/med/high), доски (`virazh3d.board.*`, поля `car`/`pr`), призраки (`virazh3d.ghost.*`, `synthGhost` для daily), дневные/недельные сиды и цели (`dailyTarget`), ежедневные события (`EVENTS`, `elimTicksDue`, `ELIM_FIRST=12`/`ELIM_TICK=9`, `eventScope`/`readEventState`, награды в `finishRun`), codec челленджа `c1.`/`u1.` (base64url, лимит 600 с), комьюнити-трассы, миссии (3/день), сезон (6 тиров), магазин/владения (`virazh3d.shop`/`owned`), NEON per-car, метрики (`virazh3d.metrics`), шаринг (карточка 900×450 canvas, landing URL, текст), реплеи (экспорт/импорт JSON), `finishRun` (единая точка начисления наград/рекордов/миссий/XP/кода вызова, звёздный бонус и `car`/`pr` в досках). |
| `hub.ts` | Все модалки хаба (`openHub('daily'|'weekly'|'events'|'season'|'shop'|'community'|'settings'|'share')`), рендер досок/событий/магазина/сезона/комьюнити/настроек, шаринг (`shareNextStep`, `sendShare`), покупка за монеты/Stars (через `online.ts`), клейм миссий/тиров. |
| `online.ts` | Опциональный онлайн-клиент: `API_URL`/`BOT_USERNAME` из `import.meta.env`, auth по `initData` (токен в `virazh3d.auth`), отправка заездов, лидерборд, инвойс Stars, `t.me`-диплинк, конфиг `/api/config` (`adsBlockId`). Без `VITE_API_URL` — no-op. |
| `ads.ts` | Rewarded-реклама Adsgram по требованию: blockId из `/api/config` или `VITE_ADSGRAM_BLOCK_ID`, лимит 5/день и кулдаун 30 с (`virazh3d.ads.<day>`), награда 120 монет, `watchRewardedAd`/`readAdsState`. |
| `menu.ts` | Хаб и оверлеи: `loadCars`, гараж (базы, модели, покупка/выбор, звёздные гейты, `prefetchBase`, вкладки и апгрейды, `applySelectedTuning`, `syncShowroom`, PR, `updateGarage`, `garageState`, `progressionState`, `selectedCarBrief`), `runCars`/`prefetchLineup`, карты (`initMaps/openMaps/closeMaps`, звёзды и `tourStats`), `renderBest`, `syncMenuUi`, `applyLineup`, BackButton. |
| `upgrades.ts` | Прокачка в духе A8: `UPGRADE_KEYS`, цены `upgradeCost`, книга `readBook`/`buyUpgrade` (`virazh3d.upgrades`), `tuningFor`/`tunedCar` → `CarTuning`, `tunedStats`, `performanceRating`. |
| `progression.ts` | Звёзды World Tour (`driverStars`, 23 карты, `MAP_COUNT`), гейты коллекций (`BASE_STARS` 0/4/12/24, `baseNeed`/`baseUnlocked`), рубежи звёзд (`STAR_REWARDS`, `pendingStarRewards`, `claimStarRewards` → `virazh3d.starRewards`), бонус за новую звезду `STAR_GAIN_BONUS = 150`. |
| `paint.ts` | Кузовные краски: палитра `PAINTS`, книга `readPaints`/`paintOf`/`setPaint` (`virazh3d.paints`), перевод sRGB → linear для шейдера. |
| `rims.ts` | Диски: палитра `RIMS`, книга `readRims`/`rimOf`/`setRim` (`virazh3d.rims`), `rimRgb` для шейдера. |
| `ui.ts` | Экраны и игровой поток: `setUi`, `startRace/toMenu/pauseRace/resumeRace`, `handleEscape`, `updateHud` (включая индикатор повреждений `#hud-damage-box` и метку события `eventHudLabel`), `tickRaceEvent` (таймеры лимита и тики выбывания), `handleEvent`, финиш и сплиты. |
| `main.ts` | Загрузка (`boot`), `applyResize`, главный цикл (`recordFrameMs`, `sampleGhost` 12.5 Гц, `applySettings` → `set_quality`/`set_fx`/`set_neon`), онбординг/маршрутизация запуска (`parseLaunch`, `?challenge=`/`?track=`), Telegram, `window.__virazh` (отладочный/тестовый API). |
| `style.css` | Стили интерфейса, container queries для меню/гаража/карт, плеер, гараж, пауза, `prefers-reduced-motion`. |

`window.__virazh`: `ready, stats, hud, events, dbg, start, toMenu, pause, resume, setInput, frame, fastForward, best, splits, maps, map, minimap, selectMap, openMaps, closeMaps, tilt, layout, cars, selectedCar, carLoaded, info, audio, setSound, uiCue, plugins, settings` (WASM-JSON), `options/setSetting` (пользовательские настройки), `coins, grantCoins, openGarage, closeGarage, garage, buy, upgrades, upgrade, paints, applyPaints, tour, tuning, player, playerToggle, playerNext, playerPrev, playerSeek`, `startDaily/startWeekly/startSeed/startEvent, tickEvent, daily/weekly, seedInfo/currentSeed, ghost(scope?), acceptChallenge/challenge, launch, share/openHub/closeHub, metrics, missions/missionClaim, season/tierClaim, shop/buyItem, photo/isPhoto, summary/replay, onboard/hideOnboarding/onboardingDone, codec{encode,decode,parseSeedInvite,parseLaunch,buildReplay,parseReplay,importReplay}, community, openHub/closeHub, sampleGhost`.

## Проверка

- `cargo test --workspace` — 58 unit-тестов (sim 41, core 3, assets 7, audio 4, plugins 3) + `virazh-render` `tests/world.rs` (бюджет мира: `< 260k` верт, `< 300k` tris).
- `node --test server/worker.test.mjs` — 9 тестов бэкенда.
- `cargo check -p virazh-render --target wasm32-unknown-unknown` — без предупреждений.
- `cd web && npx tsc --noEmit && npm run build`.
- Playwright (Chromium + SwiftShader) в `/tmp/opencode`:
  - `hub-layout.mjs`, `hub-mobile.mjs` — меню/гараж/карты на 1280×720, 640×360, 784×360, 844×390 и portrait `force-land`: без выходов за экран и пересечений, все 4 базы/23 карточки доступны;
  - `hub-flow.mjs` — десктоп: плеер, гараж (выбор и загрузка ассета, синхронизация с меню), карты (Альпы/Токио), старт гонки, пауза, возврат;
  - `hub-touch.mjs` — тач 640×360: тапы по гаражу/картам/плееру (автостарт, пауза/плей, next, seek), старт гонки с тач-кнопками (тормоз/нитро), пауза, меню;
  - `hub-perf.mjs` — запросы и КБ до `ready` и через 4.5 с (машины, соперники, аудио, музыка);
  - `finish-check.mjs`, `pause-btns.mjs`, `vol-check.mjs`, `mobile-check.mjs` — финиш, кнопки паузы, громкости, мобильный HUD;
  - `manual-steer-check.mjs`, `collision-return-check.mjs`, `knock-off-check.mjs`, `dmg-layout.mjs` — ручной курс, урон/авторемонт, столкновения и вёрстка HUD повреждений; `fixes-check.mjs` — акселерометр (все ориентации, `force-land`, legacy `window.orientation`, дедупликация запроса разрешения, руление наклоном), отбойник/колёса и соперники на 3 картах, задний ход, баннер «НЕ ТУДА», таймер 10 с и авто-возврат на трассу;
  - `tilt-check.mjs`, `tilt-check2.mjs` — старые проверки акселерометра (до фикса знаков/ориентации), оставлены для справки;
  - `a8-check.mjs` — эталонная регрессия A8-физики (20 проверок: разгон, отбойник, дрифт, perfect-нитро, 23 карты, консоль без ошибок);
  - `p03-check.mjs` — P0–P3: онбординг/время до гонки, дрифт-туториал, призрак/код вызова/шеринг-хаб/метрики, challenge по коду, daily/weekly с синтетическим призраком и доской, сид-трасса/мини-карта/реплей, комьюнити, гараж NEON/краски, магазин/Stars-офлайн, сезон/миссии, фоторежим, качество/доступность, итоговые метрики (0 FAIL, 0 ошибок консоли);
  - `p03-shots.mjs` — скриншоты ключевых экранов для визуальной проверки;
  - `p4-check.mjs` — P4 «Ежедневные события»: хаб 3 событий, победа/повтор/провал и таймаут в «На выживание» (тики 12/21/30 с), «Дрифт-мастер» (2.0 с дрифта за 90 с, провал без дрифта), «Нокаут-раш» (2+ нокдауна в нитро и финиш за 60 с, провал по лимиту 60 с), награды/XP/монеты/доска/`virazh3d.events.<day>` один раз в день, персистентность после перезагрузки (0 FAIL, 0 ошибок консоли);

## Зависимости

- Rust: `wgpu 31.0.1`, `wasm-bindgen 0.2`, `wasm-bindgen-futures`, `js-sys`, `web-sys`, `bytemuck`, `glam 0.34`. Тулчейн `nightly-2026-11-08` + `wasm32-unknown-unknown` + `rust-src`, `wasm-pack`.
- Web: Node 22, `vite ^6`, `typescript ^5.6`. Playwright — только для локальных проверок (в `package.json` не входит).
- Python-скрипты ассетов: стандартная библиотека + `ffmpeg` (аудио/музыка) + CLI Sculta (окружение); для машин A8 — `numpy`, `Pillow`.

## Что требует доработки

- Музыка и SFX Asphalt 8 — demo-ассеты Gameloft: перед публичным релизом заменить на лицензионно чистые; машины уже CC-BY real GLB.
- Соперники до догрузки используют шаблон-заглушку; при медленной сети это заметно первые секунды после старта.
- Отдельной панели настроек в меню нет: mute в плеере и паузе, громкости и акселерометр — в паузе.
- Новые плагины помимо `AudioPlugin` (телеметрия/ачивки) — API готов, потребителей нет.
- PWA/офлайн-режим и standalone-сборка вне Telegram.
- Worker `virazh3d-api` задеплоен (`server/wrangler.toml`, KV `RUNS`), но секреты `BOT_TOKEN`/`WEBHOOK_SECRET` и `ADSGRAM_BLOCK_ID` не заданы: `/api/health` → `bot:false`, клиент на локальном fallback, reward-реклама выключена. Включение — `wrangler secret put`, `ADSGRAM_BLOCK_ID` в `wrangler.toml`, `node server/setup.mjs`, без пересборки фронта.
- `dist` ≈ 64 МБ: при публикации стоит вынести музыку/машины на CDN или включить более сильное сжатие.
