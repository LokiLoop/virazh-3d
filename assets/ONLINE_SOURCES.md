# Онлайн-ассеты (CC0) для «ВИРАЖ 3D»

Дата проверки и скачивания: **2026-12-29**. Склад: `assets/online/`. В набор вошли **12 позиций** (наборов/моделей/текстур/HDRI), суммарно ~28,4 МБ: 61 GLB, 3 glTF, 2 HDR, 21 JPG. Рядом с каждым набором лежат `LICENSE.txt`/`License.txt` и `SOURCE.md` с URL, автором, лицензией, AI-статусом и датой.

Политика: только **CC0 1.0** (Public Domain Dedication), без обязательной атрибуции. Все GLB проверены на сигнатуру и длину (`glTF` v2), glTF — на наличие всех `.bin` и текстур, HDR — на заголовок `#?RADIANCE`. **AI-статус раскрыт явно:** Kenney и Poly Haven — авторские/фотограмметрические работы без AI; 3dassets.dev в метаданных помечен `aiGenerated: true` (это надо учитывать при публичной публикации набора).

## Скачано

| # | Каталог в `assets/online/` | Что внутри | Источник | Автор | Лицензия | AI | Размер | Куда в игре |
| --- | --- | --- | --- | --- | --- | --- | ---: | --- |
| 1 | `cars/kenney-car-kit/` | 12 GLB: `sedan-sports`, `hatchback-sports`, `race`, `race-future`, `suv-luxury`, `suv`, `taxi`, `police`, `delivery`, `truck`, `van`, `ambulance` | https://kenney.nl/assets/car-kit | Kenney | CC0 1.0 | нет | 2,3 МБ | городской/трассовый трафик, NPC-машины, замена A8-машин в демо |
| 2 | `cars/3dassets-sports-car/` | `mid-engine-sports-car.glb` — 1,52 МБ, 48 688 tris, 8 PBR-материалов, анимации колёс/дверей | https://3dassets.dev/assets/car-park-and-road-vehicle-fleet-sports-car-900de487 | 3DAssets.dev | CC0 1.0 | **да** (`aiGenerated: true`, `claude-opus-5`) | 1,5 МБ | спорткар игрока/NPC для демо-сцены |
| 3 | `buildings/kenney-city-kit-commercial/` | 19 GLB: `building-a..n`, `building-skyscraper-a..e` | https://kenney.nl/assets/city-kit-commercial | Kenney | CC0 1.0 | нет | 3,5 МБ | коммерческая застройка и небоскрёбы (Дубай, Токио, Сан-Франциско, Лондон, Барселона) |
| 4 | `trees/kenney-nature-kit/` | 24 GLB: 6 пальм, 4 хвойных, 3 лиственных, 8 скал/клиффов, куст, цветок, 2 мостика | https://kenney.nl/assets/nature-kit | Kenney | CC0 1.0 | нет | 0,3 МБ | пальмы (Гвиана, Дубай), хвойные/лиственные (Альпы, Исландия, Невада, Китай), скалы, декор |
| 5 | `trees/3dassets-tropical-island/` | 5 GLB: `coconut-palm-tall`, `coconut-palm-leaning`, `fan-palm`, `coastal-boulder-cluster`, `rocky-headland` | https://3dassets.dev/packs/tropical-island-ecology | 3DAssets.dev | CC0 1.0 | **да** (`aiGenerated: true`) | 1,0 МБ | тропические пальмы и прибрежные скалы для Гвианы/Дубая/побережий |
| 6 | `rocks/polyhaven-rock-face-01/` | glTF 1k + bin + 3 JPG (`diff`, `nor_gl`, `arm`), 20 174 tris | https://polyhaven.com/a/rock_face_01 | Dario Barresi | CC0 1.0 | нет | 3,1 МБ | скальный массив/клифф для Альп, Исландии, Невады, Гвианы |
| 7 | `props/polyhaven-street-lamp-02/` | glTF 1k + bin + 3 JPG, 20 338 tris | https://polyhaven.com/a/street_lamp_02 | Josh Dean | CC0 1.0 | нет | 1,9 МБ | уличный фонарь для Лондона, Барселоны, Монако, Токио |
| 8 | `props/polyhaven-concrete-road-barrier-02/` | glTF 1k + bin + 3 JPG, 42 578 tris | https://polyhaven.com/a/concrete_road_barrier_02 | Amal Kumar | CC0 1.0 | нет | 2,9 МБ | бетонный отбойник для трасс и обочин |
| 9 | `textures/polyhaven-asphalt-set-1k/` | 8 JPG: `asphalt_track_*` и `asphalt_02_*` (`diff`, `nor_gl`, `arm`, `rough`) | https://polyhaven.com/a/asphalt_track , https://polyhaven.com/a/asphalt_02 | Dimitrios Savva, Rob Tuytel | CC0 1.0 | нет | 5,5 МБ | `asphalt_track` — гоночное полотно; `asphalt_02` — городской асфальт |
| 10 | `textures/polyhaven-brick-wall-04-1k/` | 4 JPG: `diff`, `nor_gl`, `arm`, `rough` | https://polyhaven.com/a/brick_wall_04 | Dario Barresi, Dimitrios Savva, Rico Cilliers | CC0 1.0 | нет | 3,5 МБ | кирпичные стены Лондона, Барселоны, Невады, Венеции |
| 11 | `hdri/polyhaven-venice-sunset-1k/` | `venice_sunset_1k.hdr`, 1024×512 | https://polyhaven.com/a/venice_sunset | Greg Zaal | CC0 1.0 | нет | 1,4 МБ | небо/IBL для Венеции, Монако, Барселоны, закатных сцен |
| 12 | `hdri/polyhaven-kloofendal-48d-partly-cloudy-puresky-1k/` | `kloofendal_48d_partly_cloudy_puresky_1k.hdr`, 1024×512 | https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky | Greg Zaal, Jarod Guest | CC0 1.0 | нет | 1,4 МБ | дневное небо с облачностью для Альп, Гвианы, Невады, Китая, Сан-Франциско |

Все исходные архивы Kenney и API-метаданные Poly Haven/3dassets проверены при скачивании; прямые ссылки на скачанные файлы зафиксированы в `SOURCE.md` рядом с наборами.

## Проверено, но не скачано (альтернативы и ограничения)

- **Quaternius Cars Pack** (CC0, 8 low-poly машин, FBX/OBJ/Blend, автор Quaternius): https://quaternius.com/packs/cars.html , зеркало Poly Pizza https://poly.pizza/bundle/Cars-Bundle-FE5IWe6OMk . Не скачано: выдача на Google Drive и Cloudflare-защита Poly Pizza не дают надёжной прямой загрузки без ручных действий; при необходимости добирается вручную.
- **Kenney City Kit Suburban / Industrial** (CC0): https://kenney.nl/assets/city-kit-suburban (zip ~3,0 МБ) и https://kenney.nl/assets/city-kit-industrial (zip ~5,1 МБ); проверены локально, но в основной набор не включены, чтобы не раздувать склад — подключаются с сайта Kenney при необходимости.
- **Poly Haven деревья — слишком тяжёлые для веба** (1k glTF-пакеты): `island_tree_02` ~46,2 МБ / 1,76 млн полигонов, `jacaranda_tree` ~214,6 МБ / 312 тыс., `tree_small_02` ~101 МБ / 4,65 млн, `fir_tree_01` ~7,85 млн полигонов. Поэтому деревья закрыты Kenney и 3dassets.dev.
- **Poly Haven `modular_urban_apartments_facade`** ~16,5 МБ / ~118 тыс. полигонов (1k glTF) — не скачано из-за веса; для зданий выбраны 19 GLB Kenney (~3,5 МБ на весь набор).
- **Poly Haven `asphalt_snow`** (https://polyhaven.com/a/asphalt_snow) — хорошая альтернатива для зимних трасс Альп/Исландии, не включена в 12 слотов; можно добрать 1k JPG по аналогии.
- **3dassets.dev, другие наборы** (все CC0, но **AI-generated**): `Car Park and Road Vehicle Fleet` — 77 моделей, ~78 МБ (https://3dassets.dev/packs/car-park-and-road-vehicle-fleet); `Tropical Island and Palm Trees` — 70 моделей, ~6,7 МБ (https://3dassets.dev/packs/tropical-island-ecology). Скачаны только выборочные модели (см. таблицу); остальные доступны на CDN. `Voxel City Districts` (171 модель, воксельный стиль) не подходит по стилю.
- **Mint.gg, небоскрёбы CC0** (AI-компания; страница https://mint.gg/free-3d-skyscraper-models): проверены прямые GLB `modern-office-skyscraper` 3,29 МБ / 19 700 tris, `glass-skyscraper-tower` 2,58 МБ, `hong-kong-apartment-tower` 3,82 МБ. Не включены: AI-происхождение и отсутствие явной пометки об обучении/генерации на уровне файла; Kenney — авторский CC0 без AI.
- **Sketchfab CC0/CC-BY**: прямые ссылки требуют OAuth-авторизации; в проекте уже есть машины CC-BY 4.0 из Sketchfab в `assets/cars-src-sc/` (см. `CREDITS.md` и `assets/car_licenses.json`).

## Замечания по использованию

- Kenney GLB — низкополигональные, цвет через материалы (без внешних текстур); хорошо подходят для массового трафика/фона и как быстрый CC0-слой. Poly Haven glTF несут PBR-текстуры рядом (`textures/`) — при импорте в игру их надо упаковать в GLB или подтягивать из той же папки.
- 3dassets.dev GLB — material-only (без image textures), метры, +Y up; спорткар имеет именованные пивоты и rigid-анимации `wheel-roll`/`steer`/`door-*`/`bonnet-*`/`boot-*`.
- Все HDR/текстуры/модели — 1k-уровня: достаточно для веба и быстрой загрузки, при необходимости 2k-версии берутся из тех же источников (Poly Haven API/сайт).
- Лицензии и источники по каждому объекту — в `LICENSE.txt`/`License.txt` и `SOURCE.md` внутри соответствующей папки. `assets/online/` не подключён к рантайму и не меняет существующие ассеты игры.
