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

## 3D-модели машин (Grab3D, CC0) и GT3 (Solstice, MIT)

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

База «Кестрел» (ключи 24–25, 2 машины GT3) собрана из экспорта `tools/blender/gt3r` по MIT-лицензии [solstice-racing](https://github.com/SamG-Coder/solstice-racing) (см. ниже).

## Вдохновение и адаптированный код: solstice-racing

Часть механик и визуальных приёмов адаптирована из [SamG-Coder/solstice-racing](https://github.com/SamG-Coder/solstice-racing) (MIT License):

- процедурные частицы-билборды: дым дрифта, дорожная пыль, эмиттеры нитро, всплески на событиях — переписаны как CPU-пул в `crates/game/src/fx.rs` и `crates/render/src/shaders.wgsl`;
- секторные сплиты круга (контрольные точки 800 и 1600 м) — `crates/sim/src/race.rs`, HUD-тост и сохранение сплитов в рекорд;
- радиальный speed/nitro-смаз в пост-шейдере (`PostU.fx`).

Бинарные ассеты (модели, текстуры) из репозитория Solstice не заимствовались: машины — Grab3D (CC0) и GT3 по MIT-соглашению, окружение — собственные модели Sculta (см. ниже) и процедурные объекты, эффекты процедурные.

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

- Трассы (23, включая 12 новых: Альпы, Барселона, Китайская стена, Дубай, Французская Гвиана, Исландия, Лондон, Монако, Невада, Порт Сан-Диего, Венеция, Токио), небо, город, пальмы, скалы, море, билборды, звук двигателя и интерфейс — процедурные, созданы для «ВИРАЖ 3D».
- Бренды, названия баз и машин исходных 26 моделей («Аврора», «Сириус», «Вега», «Антарес») вымышлены.

## 3D-модели окружения: Sculta

Стартовая ферма, портовый кран, маяк, ветрогенератор, небоскрёб, портовый склад и холмский домик спроектированы в [wrong-nebula/sculta](https://github.com/wrong-nebula/sculta) (Sculta 0.5.1, лицензия [GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html), Copyright 2026 SamG-Coder) на языке Sculta-Pipe. Исходники — в `sculta/*.sculta`, текст лицензии — в `sculta/LICENSE`.

Sculta используется только как инструмент сборки: `scripts/build_sculta.py` вызывает CLI `sculta eval --strict --profile visual --scene --out <glb> <src>`, читает GLB и упаковывает геометрию и PBR-материалы в `web/public/assets/sculta/props.bin` (формат `.vprop`: вершины `pos/normal/color/uv(material,roughness)/kind`, типы -9 PBR, -10 стекло, -11 эмиссия). Код Sculta в рантайм игры не входит; модели рендерятся собственным wgpu-рендерером «ВИРАЖ 3D». При отсутствии `props.bin` включаются процедурные упрощённые модели.

## Звук: Asphalt 8 (Gameloft)

22 звуковых эффекта (`web/public/assets/audio/`) собраны скриптом `scripts/build_audio.py` из предоставленных пользователем файлов Asphalt 8: Airborne (APK и OBB, в репозиторий не входят): wav-эффекты из OBB конвертированы `ffmpeg` в mono mp3 64–80 кбит/с, для длинных сэмплов сделана обрезка с fade-out. Состав и исходные имена — в `web/public/assets/audio/manifest.json` и таблице `SFX` в `scripts/build_audio.py`.

Плейлист — 37 треков в `web/public/assets/music/` (`manifest.json` + `.m4a` AAC-LC 32 кГц 48 кбит/с, 41 МБ), собран скриптом `scripts/build_music.py` из `.mpc` (Musepack SV8) Asphalt 8; названия/исполнители — из `ru_texts.json` (`STR_SONG_*`) и имён файлов. Мини-плеер в меню — собственный (HTMLAudioElement + WebAudio для SFX/двигателя).

Права на исходные звуки и музыку принадлежат Gameloft и исполнителям; в проекте используются как пользовательские demo-ассеты и подлежат замене на лицензионно чистые перед публичным релизом.

Проприетарные материалы Asphalt 8 (`.vxvs`, 3D-модели трасс, трассы) не интегрированы: формат закрыт, трассы — процедурные. Звук двигателя (WebAudio-синтез), UI и интерфейс — собственные.
