# Back to the Future: Трассы Цереры

Аркадная гонка для Telegram Mini App: wgpu 31 / WebGL2 (Rust → WASM) + TypeScript/Vite.

- Живая версия: https://lokiloop.github.io/virazh-3d/
- 5 баз: 4 × 6 машин Grab3D (CC0) + «Кестрел» с двумя GT3 из Solstice (MIT) — 26 моделей, см. `CREDITS.md`
- Графика: PBR-машины (basecolor + карта деталей: нормали/шероховатость/металл, clearcoat, эмиссия), мокрый асфальт с лужами, отражения неба и неона, bloom, ACES-тонмаппинг, цветокоррекция, виньетка и зерно
- Окружение: 7 PBR-моделей (стартовая ферма, краны, маяк, ветрогенератор, небоскрёб, портовый склад, домик), смоделированных в [Sculta](https://github.com/wrong-nebula/sculta) — исходники в `sculta/*.sculta`, см. `CREDITS.md`
- 11 трасс в разных биомах (побережье, неоновый город, снег, коралловые отмели, пустыня, гроза, кристаллы, гавань, холмы, лес, полярная ночь) с выбором карты, рекордами и метками трамплинов
- Дрифт, нитро, прыжки, монеты
- Портрет и ландшафт, тач и клавиатура

## Разработка

```bash
# nightly + rust-src (build-std), panic=immediate-abort, без location-detail
rustup toolchain install nightly-2026-11-08 --profile minimal --target wasm32-unknown-unknown --component rust-src
CARGO_UNSTABLE_BUILD_STD=std RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Z location-detail=none" \
  wasm-pack build crates/wasm --target web --release --out-dir ../../web/src/wasm --out-name virazh
cd web
npm install
npm run dev      # или npm run build && npm run preview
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
