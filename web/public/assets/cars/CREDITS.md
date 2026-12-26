# Ассеты и лицензии

## 3D-модели машин

24 модели скачаны с [Grab3D](https://grab3d.com/) под лицензией [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) (автор указан как Grab3D). Исходные GLB скачиваются с Grab3D в `assets/cars-src/` (в репозиторий не входят), из них скриптом `scripts/build_cars.py` собраны лёгкие `*.vcar` и текстуры `*.webp` в `web/public/assets/cars/`. Модели без реальных брендов и логотипов; названия машин и баз вымышлены.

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

## Кестрел GT3 (Solstice)

Две модели базы «Кестрел» (`kestrel/gt3.vcar`, `kestrel/gt3s.vcar`) собраны скриптом `scripts/build_gt3.py` из GT3-кузова [solstice-racing](https://github.com/SamG-Coder/solstice-racing) (автор SamG-Coder, лицензия [MIT](https://github.com/SamG-Coder/solstice-racing/blob/main/LICENSE), Copyright 2026 SamG-Coder). Исходник — плоский GLB без текстур (`tools/blender/gt3r`, Blender + `make_lite.py`), ливреи получены перекраской материалов `paint`/`accent`/`caliper`, геометрия повёрнута на 180° по Y. В репозитории Solstice нет готовых бинарных моделей, текстур и карт: его графика процедурная, поэтому трассы, небо и пропы «Виража» тоже процедурные, но палитры и приёмы биомов подстроены под настроение Solstice. Текстура `kestrel/gt3.webp` — белая заглушка 1×1 (материалы GT3 чисто цветовые, без карт).

## Остальное

- Трассы (11 биомов), небо, город, пальмы, скалы, море, билборды, звук и интерфейс — процедурные, созданы для «ВИРАЖ 3D»; идеи и палитры вдохновлены Solstice (MIT).
- Бренды, названия баз и машин («Аврора», «Сириус», «Вега», «Антарес», «Кестрел») вымышлены.
