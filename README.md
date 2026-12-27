# Back to the Future: Трассы Цереры

Аркадная гонка для Telegram Mini App: wgpu 31 / WebGL2 (Rust → WASM) + TypeScript/Vite.

- Живая версия: https://lokiloop.github.io/virazh-3d/
- 5 баз: 4 × 6 машин Grab3D (CC0) + «Кестрел» с двумя GT3 из Solstice (MIT) — 26 моделей, см. `CREDITS.md`
- Графика: PBR-машины (basecolor + карта деталей: нормали/шероховатость/металл, clearcoat, эмиссия), мокрый асфальт с лужами, отражения неба и неона, bloom, ACES-тонмаппинг, цветокоррекция, виньетка и зерно
- Окружение: 7 PBR-моделей (стартовая ферма, краны, маяк, ветрогенератор, небоскрёб, портовый склад, домик), смоделированных в [Sculta](https://github.com/wrong-nebula/sculta) — исходники в `sculta/*.sculta`, см. `CREDITS.md`
- 11 трасс в разных биомах (побережье, неоновый город, снег, коралловые отмели, пустыня, гроза, кристаллы, гавань, холмы, лес, полярная ночь) с выбором карты, рекордами и метками трамплинов
- Дрифт, нитро, прыжки, монеты
- Звук: 22 SFX + музыкальная петля (WebAudio в TS, микшер и cue-логика в Rust), переключатель «ЗВУК ВКЛ/ВЫКЛ» в меню и паузе, ползунки громкости музыки и эффектов в паузе
- Портрет и ландшафт, тач и клавиатура

## Архитектура

Rust-ядро разбито на воркспейс-крейты, фронтенд — на модули `web/src/*.ts`. Подробно — в [`ARCHITECTURE.md`](ARCHITECTURE.md).

| Крейт | Назначение |
| --- | --- |
| `crates/sim` | физика, трассы, ИИ-соперники, гонка, темы |
| `crates/core` | настройки (`Settings`), экраны (`SceneManager`) |
| `crates/assets` | форматы ассетов: VCAR (машины), VPROP (окружение), `Vertex` |
| `crates/audio` | микшер: события гонки/UI → cue, двигатель, сериализация для JS |
| `crates/plugins` | `Plugin` API, `AudioPlugin`, `PluginHost` |
| `crates/game` | интеграция: кадр, HUD, события, сцены, плагины, эффекты |
| `crates/render` | wgpu-рендерер и WGSL-шейдеры |
| `crates/wasm` | 23 экспорта wasm-bindgen для веба |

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

Тесты Rust (34):

```bash
cargo test -p virazh-sim -p virazh-core -p virazh-assets -p virazh-audio -p virazh-plugins
```

Пересборка звука из файлов Asphalt 8 (OBB/APK в репозиторий не входят, нужен `ffmpeg`):

```bash
python3 scripts/build_audio.py --obb <main.sa2.Asphalt8.obb> --apk <asphalt8.apk>
# -> web/public/assets/audio/{music.mp3, 22 cue mp3, manifest.json}
```

Пересборка моделей окружения (нужен CLI Sculta 0.5.1+, путь через `SCULTA_BIN` или `sculta` в `PATH`):

```bash
python3 scripts/build_sculta.py   # sculta/*.sculta -> web/public/assets/sculta/props.bin
```

Пересборка ассетов машин из GLB (исходники Grab3D в `assets/cars-src/`, GT3 — экспорт `tools/blender/gt3r` из Solstice):

```bash
python3 scripts/build_cars.py
python3 scripts/build_gt3.py assets/cars-src/gt3r.glb
```

Деплой — GitHub Actions (`.github/workflows/pages.yml`) на каждый push в `main`.

## Известные ограничения

- Аудио — mp3-кью, синтезированный движок и музыкальная петля; громкость музыки и эффектов регулируется ползунками в паузе (отдельной панели настроек в меню нет).
- Проприетарные ресурсы Asphalt 8 (`.vxvs`, 3D-модели, трассы) не интегрированы: формат закрыт и несовместим с VCAR/процедурными трассами.
- Нет PWA/офлайн-режима; цены машин в гараже отображаются, но покупка за монеты не реализована.
