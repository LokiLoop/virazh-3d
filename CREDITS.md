# Ассеты и лицензии

## Машины Asphalt 8 (Gameloft) — demo-ассеты

18 моделей в 3 базах (`lemans`, `hyper`, `streets`, ключи 26–43) собраны скриптом `scripts/build_a8_cars.py` из предоставленных пользователем файлов Asphalt 8: Airborne (OBB, в репозиторий не входит): PIG-меши `models/car_*_low.pig` → `*.vcar` (VCAR v2), TGA/KTY11-текстуры (ETC1) → basecolor `*.webp` + карты деталей `*_d.webp` в `web/public/assets/cars/{lemans,hyper,streets}/`.

| База | Машина | Ключ | Класс | Цена |
| --- | --- | --- | --- | --- |
| Легенды Ле-Мана | Ferrari LaFerrari | 26 | S | 12000 |
| Легенды Ле-Мана | Ferrari FXX | 27 | S | 11500 |
| Легенды Ле-Мана | Maserati MC12 | 28 | S | 10500 |
| Легенды Ле-Мана | Ford GT | 29 | A | 7000 |
| Легенды Ле-Мана | McLaren P1 | 30 | S | 12500 |
| Легенды Ле-Мана | Koenigsegg One:1 | 31 | S | 13000 |
| Гиперкары | Lamborghini Veneno | 32 | S | 13500 |
| Гиперкары | Pagani Huayra | 33 | S | 12000 |
| Гиперкары | Bugatti Veyron | 34 | S | 11500 |
| Гиперкары | SSC Tuatara | 35 | S | 13000 |
| Гиперкары | W Motors Lykan | 36 | S | 14000 |
| Улица и трек | Nissan GT-R Nismo | 37 | A | 6500 |
| Улица и трек | Jaguar F-Type | 38 | A | 5500 |
| Улица и трек | Mercedes SLS AMG | 39 | A | 7000 |
| Улица и трек | Dodge Challenger SRT | 40 | B | 4200 |
| Улица и трек | Mazda Furai | 41 | A | 6800 |
| Улица и трек | Lamborghini Urus | 42 | B | 4800 |
| Улица и трек | Renault Clio RS | 43 | C | 1200 |

Названия, внешний вид и звуки принадлежат их правообладателям (Gameloft, автопроизводители). В проекте используются как пользовательские demo-ассеты и подлежат замене на лицензионно чистые перед публичным релизом.

## 3D-модели: Кестрел GT3 (Solstice, MIT)

Две модели базы «Кестрел» (ключи 24–25, `kestrel/gt3.vcar`, `kestrel/gt3s.vcar`) собраны скриптом `scripts/build_gt3.py` из GT3-кузова [solstice-racing](https://github.com/SamG-Coder/solstice-racing) (см. ниже).

## Вдохновение и адаптированный код: solstice-racing

Часть механик и визуальных приёмов адаптирована из [SamG-Coder/solstice-racing](https://github.com/SamG-Coder/solstice-racing) (MIT License):

- процедурные частицы-билборды: дым дрифта, дорожная пыль, эмиттеры нитро, всплески на событиях — переписаны как CPU-пул в `crates/game/src/fx.rs` и `crates/render/src/shaders.wgsl`;
- секторные сплиты круга (контрольные точки 800 и 1600 м) — `crates/sim/src/race.rs`, HUD-тост и сохранение сплитов в рекорд;
- радиальный speed/nitro-смаз в пост-шейдере (`PostU.fx`).

Бинарные ассеты (модели, текстуры) из репозитория Solstice не заимствовались: машины — Кестрел GT3 по MIT-соглашению и demo-ассеты Asphalt 8, окружение — модели Sculta и demo-модели Asphalt 8 (см. ниже) и процедурные объекты, эффекты процедурные.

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

## Остальное

- Трассы (23 авторские, включая 12 новых: Альпы, Барселона, Китайская стена, Дубай, Французская Гвиана, Исландия, Лондон, Монако, Невада, Порт Сан-Диего, Венеция, Токио), небо, город, пальмы, скалы, море, билборды, звук двигателя и интерфейс — процедурные, созданы для «ВИРАЖ 3D».
- Название базы и машин «Кестрел» вымышлено; остальные машины — demo-ассеты Asphalt 8 (см. выше).

## 3D-модели окружения: Sculta

Стартовая ферма, портовый кран, маяк, ветрогенератор, небоскрёб, портовый склад и холмский домик спроектированы в [wrong-nebula/sculta](https://github.com/wrong-nebula/sculta) (Sculta 0.5.1, лицензия [GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html), Copyright 2026 SamG-Coder) на языке Sculta-Pipe. Исходники — в `sculta/*.sculta`, текст лицензии — в `sculta/LICENSE`.

Sculta используется только как инструмент сборки: `scripts/build_sculta.py` вызывает CLI `sculta eval --strict --profile visual --scene --out <glb> <src>`, читает GLB и упаковывает геометрию и PBR-материалы в `web/public/assets/sculta/props.bin` (формат `.vprop`: вершины `pos/normal/color/uv(material,roughness)/kind`, типы -9 PBR, -10 стекло, -11 эмиссия). Код Sculta в рантайм игры не входит; модели рендерятся собственным wgpu-рендерером «ВИРАЖ 3D». Скрипт `scripts/build_a8_props.py` дописывает в тот же `props.bin` 14 demo-моделей Asphalt 8 (итого 21 модель), сохраняя 7 базовых Sculta-моделей. При отсутствии `props.bin` включаются процедурные упрощённые модели.

## 3D-модели окружения: Asphalt 8 (Gameloft)

14 моделей окружения в `web/public/assets/a8/a8_props.bin` (и в общем `web/public/assets/sculta/props.bin`, который грузит рантайм) извлечены скриптом `scripts/build_a8_props.py` из demo OBB Asphalt 8: Airborne (PIG-меши `models/*.pig`, vertex color из DF-текстур ETC1/KTY11):

| Модель | Источник (A8) | Где используется |
| --- | --- | --- |
| `a8_skytree`, `a8_tokyotower`, `a8_cocoon`, `a8_goverment`, `a8_roppongi`, `a8_shinjuku` | башни Токио | небоскрёбы-лэндмарки Токио и высотные здания City/Coast |
| `a8_buddha`, `a8_bodhisattva` | статуи | Китайская стена |
| `a8_fountain` | фонтан | Дубай |
| `a8_mailbox`, `a8_streetlight` | почтовый ящик, фонарь | Лондон |
| `a8_lifeguard` | спасательная вышка | Барселона |
| `a8_subway`, `a8_bamboo` | вход в метро, бамбук | Токио |

Текстуры не поставляются: цвет запечён в вершины (sRGB→linear), эмиссивные материалы получили kind -11. У каждой модели есть дешёвый процедурный fallback в `crates/render/src/mesh.rs` на случай отсутствия пака. Права принадлежат Gameloft; используются как пользовательские demo-ассеты в некоммерческом фан-проекте и подлежат замене на лицензионно чистые перед публичным релизом.

## Звук: Asphalt 8 (Gameloft)

22 звуковых эффекта (`web/public/assets/audio/`) собраны скриптом `scripts/build_audio.py` из предоставленных пользователем файлов Asphalt 8: Airborne (APK и OBB, в репозиторий не входят): wav-эффекты из OBB конвертированы `ffmpeg` в mono mp3 64–80 кбит/с, для длинных сэмплов сделана обрезка с fade-out. Состав и исходные имена — в `web/public/assets/audio/manifest.json` и таблице `SFX` в `scripts/build_audio.py`.

Плейлист — 37 треков в `web/public/assets/music/` (`manifest.json` + `.m4a` AAC-LC 32 кГц 48 кбит/с, 41 МБ), собран скриптом `scripts/build_music.py` из `.mpc` (Musepack SV8) Asphalt 8; названия/исполнители — из `ru_texts.json` (`STR_SONG_*`) и имён файлов. Мини-плеер в меню — собственный (HTMLAudioElement + WebAudio для SFX/двигателя).

Права на исходные звуки и музыку принадлежат Gameloft и исполнителям; в проекте используются как пользовательские demo-ассеты и подлежат замене на лицензионно чистые перед публичным релизом.

Помимо 14 указанных demo-моделей окружения, проприетарные материалы Asphalt 8 (`.vxvs`, геометрия трасс) не интегрированы: формат закрыт, трассы — процедурные. Звук двигателя (WebAudio-синтез), UI и интерфейс — собственные.

## Трассы OpenStreetMap (ODbL 1.0)

5 трасс (id 23–27) построены по геометрии реальных автодромов из OpenStreetMap: контрольные точки взяты из OSM-relation и пересчитаны скриптом `assets/incoming/tools/build_tracks.py`; длины масштабированы под аркадный баланс (2950/2980/2850/2880/2920 м), планировки сохраняют узнаваемые повороты. Данные распространяются на условиях Open Database License 1.0 (ODbL), требуется атрибуция и share-alike для изменённой базы данных; полный текст и исходные JSON — в `assets/incoming/tracks/LICENSE.md` и `assets/incoming/tracks/`.

| id | Трасса | OSM relation | Длина, м |
| --- | --- | --- | --- |
| 23 | Монца (Autodromo Nazionale Monza) | [284565](https://www.openstreetmap.org/relation/284565) | 2950 |
| 24 | Спа-Франкоршам (Circuit de Spa-Francorchamps) | [284560](https://www.openstreetmap.org/relation/284560) | 2980 |
| 25 | Интерлагос (Autódromo José Carlos Pace) | [6781071](https://www.openstreetmap.org/relation/6781071) | 2850 |
| 26 | Ред Булл Ринг (Red Bull Ring) | [5309181](https://www.openstreetmap.org/relation/5309181) | 2880 |
| 27 | Зандвоорт (Circuit Zandvoort) | [13545573](https://www.openstreetmap.org/relation/13545573) | 2920 |

© OpenStreetMap contributors, ODbL 1.0 (https://www.openstreetmap.org/copyright). Атрибуция также указана в комментариях к `Spec` в `crates/sim/src/track.rs`.

## CC0-склад для замены (`assets/online/`)

12 наборов (61 GLB, 3 glTF, 2 HDRI, 21 JPG, ~28,4 МБ) скачаны из открытых источников только под CC0 1.0: Kenney (Car Kit, City Kit Commercial, Nature Kit — без AI), Poly Haven (Rock Face 01, Street Lamp 02, Concrete Road Barrier 02, Asphalt, Brick Wall 04, Venice Sunset, Kloofendal 48d — без AI) и 3dassets.dev (Sports Car, Tropical Island — явно помечены `aiGenerated: true`). У каждого набора лежат `LICENSE.txt`/`License.txt` и `SOURCE.md`; полная таблица источников, лицензий, AI-статуса и ограничений — в [`assets/ONLINE_SOURCES.md`](assets/ONLINE_SOURCES.md). Склад пока не подключён к рантайму и предназначен для замены demo-ассетов Asphalt 8 перед публичным релизом.

Полная инвентаризация OBB Asphalt 8 (биомы, скайбоксы, модели, шорт-лист) — в [`assets/A8_SOURCES.md`](assets/A8_SOURCES.md).
