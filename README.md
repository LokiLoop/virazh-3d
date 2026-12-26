# Back to the Future: Трассы Цереры

Аркадная гонка для Telegram Mini App: wgpu 31 / WebGL2 (Rust → WASM) + TypeScript/Vite.

- Живая версия: https://lokiloop.github.io/virazh-3d/
- 4 базы × 6 машин (24 процедурно облегчённые модели Grab3D CC0, см. `CREDITS.md`)
- Графика: PBR-машины (basecolor + карта деталей: нормали/шероховатость/металл, clearcoat, эмиссия), мокрый асфальт с лужами, отражения неба и неона, bloom, ACES-тонмаппинг, цветокоррекция, виньетка и зерно
- Трасса 2400 м: закатное побережье, город, дрифт, нитро, прыжки, монеты
- Портрет и ландшафт, тач и клавиатура

## Разработка

```bash
wasm-pack build crates/wasm --target web --release --out-dir ../../web/src/wasm --out-name virazh
cd web
npm install
npm run dev      # или npm run build && npm run preview
```

Пересборка ассетов машин из GLB (нужны исходники Grab3D в `assets/cars-src/`):

```bash
python3 scripts/build_cars.py
```

Деплой — GitHub Actions (`.github/workflows/pages.yml`) на каждый push в `main`.
