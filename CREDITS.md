# Ассеты и лицензии

## 3D-модели машин

24 модели скачаны с [Grab3D](https://grab3d.com/) под лицензией [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) (автор указан как Grab3D). Исходные GLB скачиваются с Grab3D в `assets/cars-src/` (в репозиторий не входят), из них скриптом `scripts/build_cars.py` собраны лёгкие `*.vcar` (формат VCAR v2: геометрия + материал), basecolor-текстуры `*.webp` и карты деталей `*_d.webp` (нормали/шероховатость/металл) в `web/public/assets/cars/`. Модели без реальных брендов и логотипов; названия машин и баз вымышлены.

| База | Машина | Модель Grab3D |
| --- | --- | --- |
| Аврора | Аврора R9 | [1980s Sports Car](https://grab3d.com/models/vehicles/1980s-sports-car/) |
| Аврора | Аврора ZR | [1990s Sports Car](https://grab3d.com/models/vehicles/1990s-sports-car/) |
| Аврора | Аврора Атом | [Atomic Age Car](https://grab3d.com/models/vehicles/atomic-age-car/) |
| Аврора | Аврора Купе | [1970s Coupe](https://grab3d.com/models/vehicles/1970s-coupe/) |
| Аврора | Аврора Седан | [1980s Sedan](https://grab3d.com/models/vehicles/1980s-sedan/) |
| Аврора | Аврора Хэтч | [1990s Hatchback](https://grab3d.com/models/vehicles/1990s-hatchback/) |
| Сириус | Сириус GT | [1960s Sports Car](https://grab3d.com/models/vehicles/1960s-sports-car/) |
| Сириус | Сириус Кабрио | [1960s Convertible](https://grab3d.com/models/vehicles/1960s-convertible/) |
| Сириус | Сириус Роадстер | [1950s Roadster](https://grab3d.com/models/vehicles/1950s-roadster/) |
| Сириус | Сириус Классик | [1950s Sedan](https://grab3d.com/models/vehicles/1950s-sedan/) |
| Сириус | Сириус Вагон | [1950s Station Wagon](https://grab3d.com/models/vehicles/1950s-station-wagon/) |
| Сириус | Сириус Микро | [1960s Microbus](https://grab3d.com/models/vehicles/1960s-microbus/) |
| Вега | Вега RS | [Rally Car](https://grab3d.com/models/vehicles/rally-car/) |
| Вега | Вега ST | [1980s Hatchback](https://grab3d.com/models/vehicles/1980s-hatchback/) |
| Вега | Вега Оффроуд | [1990s Off Roader](https://grab3d.com/models/vehicles/1990s-off-roader/) |
| Вега | Вега Вэн | [1980s Van](https://grab3d.com/models/vehicles/1980s-van/) |
| Вега | Вега 90 | [1990s Compact Car](https://grab3d.com/models/vehicles/1990s-compact-car/) |
| Вега | Вега 60 | [1960s Compact Car](https://grab3d.com/models/vehicles/1960s-compact-car/) |
| Антарес | Антарес V8 | [Muscle Car](https://grab3d.com/models/vehicles/muscle-car/) |
| Антарес | Антарес Лоу | [Lowrider](https://grab3d.com/models/vehicles/lowrider/) |
| Антарес | Антарес Пикап | [1970s Pickup Truck](https://grab3d.com/models/vehicles/1970s-pickup-truck/) |
| Антарес | Антарес Седан | [1970s Sedan](https://grab3d.com/models/vehicles/1970s-sedan/) |
| Антарес | Антарес Универсал | [1980s Station Wagon](https://grab3d.com/models/vehicles/1980s-station-wagon/) |
| Антарес | Антарес Хэтч | [1970s Hatchback](https://grab3d.com/models/vehicles/1970s-hatchback/) |

## Остальное

- Трасса, небо, город, пальмы, скалы, море, билборды, звук и интерфейс — процедурные, созданы для «ВИРАЖ 3D».
- Бренды, названия баз и машин («Аврора», «Сириус», «Вега», «Антарес») вымышлены.

## Вдохновение и адаптированный код: solstice-racing

Часть механик и визуальных приёмов адаптирована из [SamG-Coder/solstice-racing](https://github.com/SamG-Coder/solstice-racing) (MIT License):

- процедурные частицы-билборды: дым дрифта, дорожная пыль, эмиттеры нитро, всплески на событиях — переписаны как CPU-пул в `crates/game/src/fx.rs` и `crates/render/src/shaders.wgsl`;
- секторные сплиты круга (контрольные точки 800 и 1600 м) — `crates/sim/src/race.rs`, HUD-тост и сохранение сплитов в рекорд;
- радиальный speed/nitro-смаз в пост-шейдере (`PostU.fx`).

Бинарные ассеты (модели, текстуры) из репозитория Solstice не заимствовались: все машины — Grab3D (CC0), окружение и эффекты процедурные.

```
MIT License

Copyright (c) 2026 SamG-Coder

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
