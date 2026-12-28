# VELOCITY X: NITRO RUSH

Аркадная гонка для Telegram Mini App: wgpu 31 / WebGL2 (Rust → WASM) + TypeScript/Vite. (Ранее — «Back to the Future: Трассы Цереры».)

- Живая версия: https://lokiloop.github.io/virazh-3d/
- 44 машины в 8 базах, см. `CREDITS.md`: 26 из Grab3D (CC0) и Solstice (MIT) + 18 из Asphalt 8 (Gameloft; demo-ассеты до замены на лицензионно чистые)
- Гараж: 3D-шоурум (подиум на трассе, орбитальная камера, `wasmSetShowroom`), 8 баз, 6 моделей в базе, вкладки Performance/Nitro/Tuning/Paint/Rims/Body Kits, PR (Performance Rating) и 5 осей прокачки (speed/accel/handling/nitro/brake, по 5 уровней, цены в монетах, `localStorage['virazh3d.upgrades']`), 10 кузовных красок (шейдерный перекрас clearcoat-панелей по машине, `wasmSetPaint`, `localStorage['virazh3d.paints']`); тюнинг выбранной машины уходит в симуляцию (`wasmSetTuning`). награда за заезд: собранные монеты ×10 + бонус за место (1000/650/350/200) + чистые обгоны ×25. Покупка машин временно отключена (`CAR_PURCHASES = false` в `web/src/menu.ts`) — все 44 машины открыты, ключ монет `virazh3d.coins` сохранён
- 23 уникальные трассы с выбором карты, рекордами, звёздами World Tour и метками трамплинов (1-е место — 3 звезды, 2-е — 2, 3-е — 1; прогресс ★ N/69 в шапке карты и на карточке рекорда, звёзды на панели финиша): 11 исходных биомов + Альпы, Барселона, Китайская стена, Дубай, Французская Гвиана, Исландия, Лондон, Монако, Невада, Порт Сан-Диего, Венеция, Токио. Каждая — свой закрытый сплайн (centripetal Catmull-Rom + сглаживание, равномерный arc-length LUT), без повторяющихся радиальных шаблонов
- Главное меню в стиле Velocity X (неон, тёмно-синий/маджента/циан/оранжевый): топ-бар «СЕЗОН 2026» и монеты, World Tour-карточка текущей трассы, карточка машины с PR, «СТАРТ», «ГАРАЖ», «КАРТЫ», рестайл-плеер; attract-камера за машиной над дорогой. Хаб на container queries (портрет/ландшафт/короткие экраны)
- Мини-плеер в меню: 37 треков (`.m4a`, 32 кГц / 48 кбит/с, `web/public/assets/music/manifest.json`), play/пауза, prev/next, seek, время, mute; первый тап вне плеера запускает музыку
- Графика: HDR-пайплайн (`Rgba16Float`, авто-откат на LDR sRGB8), карта теней 2048 px (3×3 PCF, радиус 120 м вокруг камеры, обновление при сдвиге/каждый 3-й кадр, авто-отключение без comparison-сэмплеров), процедурные 256 px текстуры микрорельефа и шума с мипами (нормали/шероховатость/каверна/пористость, LOD по производным), детальные материалы дороги (агрегат, трещины, лужи), моря (волновые нормали, пена, глиттер), зданий (швы, грязь, отражения окон), террейна, скал, листвы и пропов с bump-нормалями; PBR-машины (basecolor + карта деталей: нормали/шероховатость/металл, clearcoat, эмиссия), мокрый асфальт с отражениями неба и неона, bloom + анаморфный блик + лучи солнца, ACES-тонмаппинг, цветокоррекция, виньетка, FXAA 3.11 и зерно
- Окружение: 7 PBR-моделей (стартовая ферма, краны, маяк, ветрогенератор, небоскрёб, портовый склад, домик), смоделированных в [Sculta](https://github.com/wrong-nebula/sculta) — исходники в `sculta/*.sculta`, см. `CREDITS.md`; процедурные детали трасс: дорога 1 м × 8 колонок, профилированные террейны/полки, отбойники с балками и стойками, трибуна на старте, шевроны перед поворотами, PBR-пропы (парусники, моторные яхты, буи, решётчатые радиовышки с маячками, обсерватории с куполом, скалы, пальмы) и лендмарки 12 оригиналов A8 (шале, Саграда Фамилия, Китайская стена, Burj-кластер Дубая, ракета Ariane, гейзеры Исландии, Биг-Бен и London Eye, тоннели/яхты Монако, неон Невады, авианосец и мост Сан-Диего, Венеция, Tokyo Tower и тории); уровень моря выводится из минимальной высоты дороги кольца (`Track::sea_level`) с проверкой тестом, все sea-anchored объекты стоят на воде
- Дрифт и нитро в стиле Asphalt 8: тормоз (Shift/↓/S или кнопка «ТОРМОЗ») + руль на скорости ≥22 км/ч — дрифт с накоплением нитро; нитро (Space или «НИТРО») копится до 3 стадий, идеальный старт ≥70% даёт усиление, в нитро столкновение с соперником — нокдаун; авария и респавн 1.5 с. Управление: ←/→ или A/D, пауза Esc/P. Плюс прыжки и монеты
- Звук: 22 SFX + синтезированный двигатель + плейлист (WebAudio в TS, микшер и cue-логика в Rust); mute и ползунки громкости музыки/эффектов в паузе
- Telegram Mini App: ранние `ready/expand/disableVerticalSwipes/setHeader*` до инициализации WASM, `defer` для SDK, BackButton закрывает гараж/карты/паузу
- Быстрый запуск: до `__virazh.ready` грузятся WASM, манифест и только выбранная машина (~316 КБ); соперники и база гаража догружаются в `requestIdleCallback` (недостающие модели заменяются шаблоном), музыкальные файлы — по требованию
- Портрет и ландшафт, тач и клавиатура, `force-land` для портретной ориентации

## Архитектура

Rust-ядро разбито на воркспейс-крейты, фронтенд — на модули `web/src/*.ts`. Подробно — в [`ARCHITECTURE.md`](ARCHITECTURE.md).

| Крейт | Назначение |
| --- | --- |
| `crates/sim` | физика, 23 трассы, темы, ИИ-соперники, гонка |
| `crates/core` | настройки (`Settings`), экраны (`SceneManager`) |
| `crates/assets` | форматы ассетов: VCAR (машины), VPROP (окружение), `Vertex` |
| `crates/audio` | микшер: события гонки/UI → cue, двигатель, сериализация для JS |
| `crates/plugins` | `Plugin` API, `AudioPlugin`, `PluginHost` |
| `crates/game` | интеграция: кадр, HUD, события, сцены, плагины, эффекты |
| `crates/render` | wgpu-рендерер и WGSL-шейдеры |
| `crates/wasm` | 27 экспортов wasm-bindgen для веба |

## Разработка

```bash
# один раз: nightly + rust-src (build-std)
rustup toolchain install nightly-2026-11-08 --profile minimal --target wasm32-unknown-unknown --component rust-src
cargo install wasm-pack   # если ещё нет

# WASM (или: scripts/build_wasm.sh)
RUSTUP_TOOLCHAIN=nightly-2026-11-08 CARGO_UNSTABLE_BUILD_STD=std \
RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Z location-detail=none" \
  wasm-pack build crates/wasm --target web --release --out-dir ../../web/src/wasm --out-name virazh

# фронтенд
cd web
npm ci
npm run dev      # или npm run build && npm run preview
```

Тесты Rust (40):

```bash
cargo test -p virazh-sim -p virazh-core -p virazh-assets -p virazh-audio -p virazh-plugins
```

Пересборка звука из файлов Asphalt 8 (OBB/APK в репозиторий не входят, нужен `ffmpeg`):

```bash
python3 scripts/build_audio.py --obb <main.sa2.Asphalt8.obb> --apk <asphalt8.apk>
# -> web/public/assets/audio/{22 cue mp3, manifest.json}
```

Пересборка машин Asphalt 8 из OBB (нужны `numpy`, `Pillow`; `.vxvs` не используется — парсятся PIG-меши и TGA/KTY11-текстуры):

```bash
python3 scripts/build_a8_cars.py [путь_к_obb]   # или A8_OBB=...; аргументы — ключи машин для частичной пересборки
# -> web/public/assets/cars/{lemans,hyper,streets}/*.{vcar,webp,_d.webp} + manifest.json (ключи 26–43)
```

Пересборка плейлиста из `.mpc` Asphalt 8 (нужен `ffmpeg` с AAC; исходники — `/tmp/a8work/music`, `ru_texts.json`):

```bash
python3 scripts/build_music.py   # -> web/public/assets/music/*.m4a + manifest.json
```

Пересборка моделей окружения (нужен CLI Sculta 0.5.1+, путь через `SCULTA_BIN` или `sculta` в `PATH`):

```bash
python3 scripts/build_sculta.py   # sculta/*.sculta -> web/public/assets/sculta/props.bin
```

Пересборка исходных 26 машин из GLB (исходники Grab3D в `assets/cars-src/`, GT3 — экспорт `tools/blender/gt3r` из Solstice):

```bash
python3 scripts/build_cars.py
python3 scripts/build_gt3.py assets/cars-src/gt3r.glb
```

Деплой — GitHub Actions (`.github/workflows/pages.yml`) на каждый push в `main`.

## Известные ограничения

- Машины и музыка Asphalt 8 — пользовательские demo-ассеты Gameloft, перед публичным релизом подлежат замене на лицензионно чистые (см. `CREDITS.md`). Трассы Asphalt 8 не переносились: 12 новых карт — процедурные сплайновые трассы с темами-пресетами и лендмарками; планировки всех 23 трасс уникальны (попарная RMS-различимость > 12 м).
- Покупка машин за монеты выключена до готовности игры (`CAR_PURCHASES = false`); включение — одна константа в `web/src/menu.ts`.
- Геометрия мира выросла ~1.7× по вершинам относительно радиальных трасс (3.8M → 6.5M вершин на все 23 карты, 6.5M / 5.6M треугольников суммарно; худшая «Китайская стена» ~424k вершин / 402k треугольников, 25.7 мс native release): строится одна трасса при выборе карты и кэшируется.
- Соперники на первых секундах могут использовать шаблон-заглушку, пока модель догружается в фоне; выбор другой машины/базы в гараже грузит ассет по требованию.
- Настройки звука — mute в меню-плеере (`#pl-mute`) и паузе, громкости музыки/эффектов — ползунки в паузе; отдельной панели настроек нет.
- `dist` ≈ 74 МБ статики (машины 28 МБ, музыка 41 МБ, звук 2 МБ, `props.bin` 1.1 МБ) — грузится лениво в браузер, но требует статического хостинга с большим лимитом.
- Нет PWA/офлайн-режима.
