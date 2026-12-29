# Asphalt 8: инвентаризация ассетов по биомам

Отчёт составлен 2026-12-29 по OBB-архиву, предоставленному пользователем (в репозиторий OBB не входит). Цель — понять, что в нём есть по 12 биомам и что имеет смысл извлечь для окружения «ВИРАЖ 3D». Существующий код (`scripts/build_a8_cars.py`, `web/src/**`, `crates/**`) не изменялся.

> **Лицензия Gameloft.** Все ассеты Asphalt 8 (модели, текстуры, музыка, звуки, уровни) защищены авторским правом Gameloft и правообладателей. В проекте они допускаются только как **demo-ассеты** (как уже используемые машины, музыка и SFX из `CREDITS.md`) и **подлежат замене на лицензионно чистые перед публичным релизом**. OBB и извлечённые из него файлы нельзя коммитить в репозиторий или распространять как часть игры. Лицензионно чистый склад CC0 для замены: `assets/online/` + `assets/ONLINE_SOURCES.md`.

## Источник и общая структура OBB

- Архив: `/home/andrey/a8tmp/gameloft/games/GloftA8HP/main.sa2.Asphalt8.obb` — 1 631 676 938 байт (~1.63 ГБ), 8218 записей ZIP (включая каталоги), 8193 файла.
- Распакованный объём: **2937.77 МБ** (~2.94 ГБ).
- `models/` — 2724 `.pig` (378.29 МБ), `textures_android/` — 3727 файлов (2172.74 МБ: 3167 базовых текстур 1804.98 МБ + 560 alpha-пар `*.tga__alpha` 367.77 МБ).
- Прочее: `music/` 60 `.mpc` (141.81 МБ), `sounds/` 506 (77.40 МБ), `levels/` 28 (8.99 МБ), `pvs/` 16 (65.72 МБ), `collisions/` 350 (18.62 МБ), `anims/` 128 (2.78 МБ), `shaders/` 189 (1.11 МБ). Музыка и SFX уже описаны в `CREDITS.md`.
- Полные листинги и сводки по биомам лежат вне репозитория: `/tmp/opencode/a8_obb_list.txt`, `/tmp/opencode/a8_compact.txt`, `/tmp/opencode/a8_models_summary.txt`; декодированные превью — `/tmp/opencode/a8_preview/` (временные файлы).

### Форматы

- **Текстуры.** Большинство `.tga` — контейнер `KTY11` (magic `\xabKTY`), ETC1-блоки; декодируется `build_a8_cars.decode_kty` (проверено на 16 ключевых текстурах, см. `a8_preview`). Исключения: по прежней проверке 167 файлов не-KTY — 116 PVR3 (UI/машины) и 46+5 raw/иное; в ключевых для окружения найден **`san_sky_01.tga` — PVR3 1024² RGBA**, текущим `decode_kty` не берётся.
- **Alpha-пары.** Для многих материалов рядом лежит `*.tga__alpha` (560 файлов, 367.77 МБ): это отдельная карта прозрачности, а не самостоятельная текстура.
- **PIG.** Геометрия/материалы в контейнере PIG (LZ4-сжатые буферы). `build_a8_cars.parse_pig` разбирает статические/скиннинговые меши (см. таблицу проверки); на `chn_prop_dragon*.pig` и `dub_prop_chopper.pig` падает — нужен отдельный разбор (вероятно, другой вариант PIG/анимационный контейнер).
- **Суффиксы.** `_df`/`_d` — diffuse, `_dfa`/`_d_alpha` — diffuse с alpha, `_nm` — normal, `_mk`/`_spec` — mask/specular, `lm_*` — в основном lightmap (запечённое освещение), а не базовый цвет; `2l`/`3l`/`_low`/`low_*` — LOD-версии.

## Сводная таблица по биомам

Размеры — суммарные несжатые байты файлов с соответствующим префиксом (МБ = 10^6 байт), без учёта legacy-Лондона (`ldn_*`/`lnd_*`, см. отдельный раздел).

| Префикс | Биом | PIG, шт / МБ | Текстуры base, шт / МБ | Alpha-пары, шт / МБ | Уровень в `levels/` |
| --- | --- | ---: | ---: | ---: | --- |
| `alp` | Альпы | 144 / 9.11 | 72 / 50.67 | 13 / 11.99 | `alps_track.bclara` + `alps_track.texturestreaming` |
| `bar` | Барселона | 188 / 15.83 | 294 / 81.98 | 75 / 27.19 | `barcelona_track.bclara` + `barcelona_track.texturestreaming` |
| `chn` | Китай / Великая стена | 387 / 23.27 | 186 / 140.83 | 27 / 23.53 | `china_track.bclara` + `china_track.texturestreaming` |
| `dub` | Дубай / UAE | 230 / 32.41 | 217 / 114.83 | 16 / 20.07 | `dubai_track.bclara` + `uae_track.texturestreaming`* |
| `guy` | Французская Гвиана | 214 / 17.26 | 136 / 132.37 | 18 / 15.18 | `guiana_track.bclara` + `guiana_track.texturestreaming` |
| `ice` | Исландия | 189 / 13.75 | 139 / 91.20 | 47 / 44.40 | `iceland_track.bclara` + `iceland_track.texturestreaming` |
| `ldn2` | Лондон (новый) | 173 / 19.25 | 61 / 59.50 | 1 / 0.86 | `london_track.bclara` + `london_track.texturestreaming` |
| `mon` | Монако | 68 / 5.24 | 54 / 34.46 | 34 / 18.47 | `monaco_track.bclara` + `monaco_track.texturestreaming` |
| `nev` | Невада | 189 / 15.87 | 145 / 84.63 | 22 / 26.17 | `nevada_desert_track.bclara` + `nevada_desert_track.texturestreaming` |
| `san` | Сан-Франциско | 213 / 45.47 | 205 / 102.57 | 70 / 53.41 | `san_francisco_track.bclara` + `san_francisco_track.texturestreaming` |
| `tok` | Токио | 252 / 21.02 | 293 / 121.58 | 27 / 3.99 | `neo_tokyo.bclara` + `neo_tokyo.texturestreaming` |
| `ven` | Венеция | 58 / 11.64 | 97 / 158.74 | 23 / 23.33 | `venice_track.bclara` + `venice_track.texturestreaming` |

Уровни: `levels/libraries.blibclara` (3.17 МБ) — общая библиотека, `levels/menu.bclara` (46 КБ), `levels/test_*.bclara` — тесты. *У Дубая нет `dubai_track.texturestreaming`: используется `levels/uae_track.texturestreaming` (5.7 КБ). PVS: 16 файлов 0.94–12.18 МБ (`pvs/china_track_eventdef_chn_3.pvs` 12.18 МБ — крупнейший, `pvs/venice_track.pvs` 0.94 МБ — меньший). BCLARA/BCLARA-PVS — закрытые форматы описания трасс/видимости; для извлечения геометрии и текстур они не нужны.

## Что вытаскивать в первую очередь

Шорт-лист по категориям (все пути и размеры проверены по листингу OBB).

**Небо (KTY11, декодированы и просмотрены)**

| Файл в OBB | Размер | Комментарий |
| --- | ---: | --- |
| `textures_android/alp_skybox.tga` | 5.30 МБ | дневное небо/облака, 2048² |
| `textures_android/bar_skybox.tga` | 5.20 МБ | дневное небо, 2048²; его же использует Монако |
| `textures_android/chn_sky_01.tga` | 5.26 МБ | дневное небо, 2048² |
| `textures_android/dub_skybox4.tga` | 1.31 МБ | голубое небо, 1024² |
| `textures_android/guy_skybox.tga` | 1.28 МБ | небо джунглей/космодрома, KTY11 1024² |
| `textures_android/sky_iceland.tga` | 1.30 МБ | небо Исландии, 1024² |
| `textures_android/sky_nevada.tga` | 1.31 МБ | небо Невады, 1024² |
| `textures_android/tok_skybox.tga` | 5.15 МБ | ночное небо Токио, 2048² |
| `textures_android/ven_skybox.tga` | 5.33 МБ | дневное небо Венеции, 2048² |
| `textures_android/ldn_skydome2.tga` | 5.26 МБ | небо старого Лондона, 2048² |

**Landmark-текстуры (диффуз/атласы)**

| Файл в OBB | Размер | Комментарий |
| --- | ---: | --- |
| `textures_android/bar_prop_sagrada_df.tga` | 251.3 КБ | атлас Саграда Фамилия + деревья, 512² |
| `textures_android/bar_prop_maremagnum_df.tga` | 952.5 КБ | фасад Mare Magnum, 1024² |
| `textures_android/chn_prop_dragon_df.tga` | 233.0 КБ | атлас дракона, 512² |
| `textures_android/dub_prop_jumeirahbigbuildings_df.tga` | 203.3 КБ | фасады башен Jumeirah, 512² |
| `textures_android/guy_prop_spaceshuttle_df.tga` | 1.14 МБ | шаттл, 1024² |
| `textures_android/ice_prop_church_df.tga` | 742.7 КБ | церковь, 1024² |
| `textures_android/nev_prop_mexicanhouses_df.tga` | 203.3 КБ | мексиканские дома, 512² |
| `textures_android/san_prop_battleship_01_df.tga` | 886.1 КБ | линкор, 1024² |
| `textures_android/tok_tier3_buidling_tokyotower_df.tga` | 317.6 КБ | Tokyo Tower (в имени OBB опечатка `buidling`) |
| `textures_android/ven_lm_landmark_zone_sm.tga` | 4.17 МБ | плотный атлас/лайтмап фасадов Венеции, 2048² |
| `textures_android/ldn_landmarks01_d.tga` | 3.48 МБ | атлас лондонских landmarks, 3.48 МБ |

**Готовые модели (PIG)**

| Файл в OBB | Размер | Комментарий |
| --- | ---: | --- |
| `models/ven_landmark_zone_sm.pig` | 1.25 МБ | 77.8k v / 53.2k tris, 22 материала — лучший кандидат на извлечение |
| `models/bar_race_22_buildings_staticmesh.pig` | 413.2 КБ | 30.3k v / 16.8k tris, 12 материалов |
| `models/san_prop_jet01.pig` | 102.9 КБ | 5.5k v / 5.5k tris, 1 материал |
| `models/guy_prop_spaceshuttle.pig` | 78.7 КБ | 3.1k v / 3.9k tris, 1 материал |
| `models/ice_town.pig` | 280.9 КБ | 14.6k v / 10.2k tris, 8 материалов |
| `models/alp_area_10_props.pig` | 254.2 КБ | 14.9k v / 10.8k tris, 8 материалов |
| `models/tok_tier3_building_tokyotower.pig` | 13.3 КБ | 1.1k v / 672 tris, 2 материала |
| `models/chn_landmark_bigstatue_a.pig` | 73.9 КБ | 2.0k v / 3.4k tris, 1 материал |
| `models/nev_smallbridge.pig` | 316.3 КБ | 17.2k v / 13.3k tris, 3 материала |
| `models/mon_area_05_buildings.pig` | 404.3 КБ | 26.6k v / 12.5k tris, 2 материала |

**Дорога (тайлы/атласы асфальта)**

| Файл в OBB | Размер | Комментарий |
| --- | ---: | --- |
| `textures_android/alp_atlas_asphalt_snow_df.tga` | 3.23 МБ | зимний асфальт/снег |
| `textures_android/chn_tile_asphalt_d_df.tga` | 4.32 МБ | асфальт Китая |
| `textures_android/dub_atlas_asphalt_a_df.tga` | 3.85 МБ | асфальт Дубая |
| `textures_android/guy_atlas_asphalt_01_df.tga` | 3.43 МБ | асфальт Гвианы |
| `textures_android/ice_atlas_asphalt_snow_df.tga` | 3.32 МБ | асфальт/снег Исландии |
| `textures_android/nev_atlas_asphalt_a_df.tga` | 2.87 МБ | асфальт Невады |
| `textures_android/san_atlas_asphalt_a_df.tga` | 3.77 МБ | асфальт Сан-Франциско |
| `textures_android/tok_atlas_asphalt_df.tga` | 3.52 МБ | асфальт Токио (+ `_nm`) |
| `textures_android/ven_atlas_asphalt_01.tga` | 3.41 МБ | асфальт/брусчатка Венеции |
| `textures_android/bar_tile_asphalt03_df.tga` | 863.9 КБ | асфальт Барселоны |
| `textures_android/mon_asphalt_stuffs.tga` | 929.7 КБ | сборный асфальт Монако |

Практический вывод: начать с **скайбоксов/панорам** (7–10 текстур, 25–30 МБ, сразу дают узнаваемое небо), затем **landmark-атласов и 2–3 готовых PIG-моделей** (Венеция, Барселона, Сан-Франциско, Гвиана), затем **дорожных тайлов/атласов** (по 3–4 МБ на биом) и растительности. Для 12 биомов полный набор асфальта — ~45–55 МБ; со скайбоксами, landmark-текстурами и 10–15 моделями укладывается в ~100–150 МБ исходников (до сжатия в WebP/свои форматы).

## Биомы подробно

Во всех таблицах пути указаны от корня OBB; размеры — фактические размеры файлов в архиве.

### Альпы (`alp` / `alps` / `alps_track`)

Горнолыжный курорт: снег, ельники, шале, канатная дорога, мосты и скалы. Модели — `alp_area_01..11_{levelshapes,props,rocks,vegetation,vegetationbushes,2l,3l}.pig`, `alp_asphalt_*`, `alp_rfx_areas_*`, `alp_panoramas01..10.pig`. 25 `lm_*`-текстур (21.2 МБ) — в основном лайтмапы рельефа, не диффуз.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/alp_skybox.tga` | 5.30 МБ | **Небо:** KTY11 2048², дневное небо/облака; декодировано и просмотрено — готовый скайбокс. |
| `textures_android/alp_skybox2.tga` | 1.36 МБ | Второй вариант неба/облаков. |
| `textures_android/alp_panoramasa_dfa.tga` | 909.8 КБ | Панорама/дальний фон A (dfa = diffuse+alpha). |
| `textures_android/alp_panoramasb_dfa.tga` | 1.00 МБ | Панорама/дальний фон B. |
| `textures_android/alp_atlas_asphalt_snow_df.tga` | 3.23 МБ | **Дорога:** зимний асфальт/снег, 3.15 МБ. |
| `textures_android/alp_atlas_asphalt_snow_02_df.tga` | 3.24 МБ | **Дорога:** второй вариант зимнего асфальта, 3.16 МБ. |
| `textures_android/alp_tile_rocksnow_df.tga` | 914.8 КБ | Тайл скалы со снегом (0.89 МБ). |
| `textures_android/alp_tile_bridgedetails_df.tga` | 996.7 КБ | Детали мостов/перил (0.97 МБ). |
| `textures_android/alp_atlas_vegetation_dfa.tga` | 1.11 МБ | **Растительность:** ели/кусты, атлас с alpha (1.08 МБ). |
| `textures_android/alp_atlas_vehicles_df.tga` | 1.13 МБ | Атлас транспорта/техники курорта (1.10 МБ). |
| `textures_android/alp_prop_crane_dfa.tga` | 819.1 КБ | Кран/подъёмник канатной дороги (0.80 МБ). |
| `textures_android/alps_atlas_village_df.tga` | 803.9 КБ | **Здания:** атлас деревни/шале (0.79 МБ). |
| `textures_android/alps_prop_cabincar_dfa.tga` | 256.9 КБ | Кабина канатной дороги (0.25 МБ). |
| `models/alp_area_10_props.pig` | 254.2 КБ | Пропсы зоны 10: 14.9k v / 10.8k tris, 8 материалов — проверено парсером. |
| `models/alp_area_10_levelshapesb.pig` | 1.06 МБ | Крупнейшая геометрия уровня (1.06 МБ): рельеф/постройки зоны 10. |
| `models/alp_prop_rockbig.pig` | 12.4 КБ | Готовая скала: 395 v / 558 tris, 1 материал. |
| `models/alp_cablecar_cabin.pig` | 12.8 КБ | Кабина канатной дороги. |
| `models/alp_lake_water.pig` | 3.64 КБ | Озеро/вода. |
| `models/alp_prop_parachutes.pig` | 17.4 КБ | Парашюты/декор. |
| `models/alp_panoramas.pig` | 3.33 КБ | Геометрия панорам (119 v / 192 tris). |

**Что вытащить:** Небо (`alp_skybox`/`alp_skybox2` + панорамы), зимний асфальт, атлас деревни, ели, шале/канатка; из моделей — `alp_area_10_props` и `alp_prop_rockbig`. `lm_*` не тащить как diffuse.

### Барселона (`bar` / `barcelona_track`)

Городской приморский биом: Саграда Фамилия, Mare Magnum, вокзал, башни, пляж, туннели. 70 `*_staticmesh.pig` (12.2 МБ) — основной пул зданий; 188 PIG всего, 294 текстуры base (82 МБ) + 75 alpha.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/bar_skybox.tga` | 5.20 МБ | **Небо:** KTY11 2048², дневное небо (просмотрено). Используется и в Монако. |
| `textures_android/bar_skybox2.tga` | 5.24 МБ | Второй вариант неба/освещения, 2048² (5.24 МБ). |
| `textures_android/bar_skyboxref.tga` | 292.3 КБ | Отражение/референс скайбокса (0.29 МБ). |
| `textures_android/bar_tile_asphalt03_df.tga` | 863.9 КБ | **Дорога:** тайл асфальта 03 (0.86 МБ). |
| `textures_android/bar_tile_asphalt04_df.tga` | 862.5 КБ | **Дорога:** тайл асфальта 04 (0.86 МБ). |
| `textures_android/bar_decal_road01_df.tga` | 1.14 МБ | Дорожная разметка/декали (1.14 МБ). |
| `textures_android/bar_prop_sagrada_df.tga` | 251.3 КБ | **Landmark:** атлас Саграда Фамилия + деревья, 512² (просмотрено). |
| `textures_android/bar_prop_maremagnum_df.tga` | 952.5 КБ | **Landmark:** фасад/окна Mare Magnum, 1024² (просмотрено). |
| `textures_android/bar_prop_trainstation_df.tga` | 805.6 КБ | Вокзал/станция (0.81 МБ). |
| `textures_android/bar_prop_portalpau00_df.tga` | 210.4 КБ | Портал/арка Парк-де-ла-Сьютаделла? (0.21 МБ). |
| `textures_android/bar_prop_tower03_df.tga` | 54.4 КБ | Башня 03 (0.054 МБ; есть `tower01/02`). |
| `textures_android/bar_prop_lifeguardchair_df.tga` | 211.7 КБ | Спасательский стул/пляж (0.21 МБ). |
| `textures_android/bar_atlas_areas_df.tga` | 3.80 МБ | Общий атлас зон/фасадов (3.80 МБ). |
| `textures_android/bar_atlas_shops01_df.tga` | 977.2 КБ | Атлас магазинов 01 (0.98 МБ). |
| `textures_android/bar_seashore_df.tga` | 238.7 КБ | Берег/набережная (0.24 МБ). |
| `models/bar_race_22_buildings_staticmesh.pig` | 413.2 КБ | **Здания:** 30.3k v / 16.8k tris, 12 материалов. |
| `models/bar_race_23_buildings_staticmesh.pig` | 286.5 КБ | Здания трассы, 0.29 МБ. |
| `models/bar_area_01_buildings_staticmesh.pig` | 198.9 КБ | Здания зоны 01, 0.20 МБ. |
| `models/bar_tunnel_01_concrete_staticmesh.pig` | 391.1 КБ | Туннель 01, бетон, 0.39 МБ. |
| `models/bar_portalpau_staicmesh.pig` | 110.8 КБ | Портал (в OBB именно `staicmesh` без `t`), 0.11 МБ. |
| `models/bar_mapfretowers_staticmesh.pig` | 43.9 КБ | Башни Mapfre, 0.044 МБ. |
| `models/bar_sciencecenter_staticmesh.pig` | 39.4 КБ | Научный центр, 0.039 МБ. |
| `models/bar_prop_lifeguardchair.pig` | 15.1 КБ | Спасательский стул: 1.0k v / 520 tris. |

**Что вытащить:** Небо (`bar_skybox`/`bar_skybox2`), Саграда и Mare Magnum, вокзал, пляж, тайлы асфальта и `bar_race_22_buildings_staticmesh`. Для быстрого набора — `bar_prop_lifeguardchair` и `bar_prop_break_*`.

### Китай / Великая стена (`chn` / `china_track`)

Самый населённый PIG-биом: 387 моделей (23.3 МБ), 186 текстур base (140.8 МБ) + 27 alpha. Деревни/храмы/бамбук, Великая стена, статуи, дракон; 60 vegetation-PIG (2.9 МБ).

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/chn_sky_01.tga` | 5.26 МБ | **Небо:** KTY11 2048², дневное небо (просмотрено). |
| `textures_android/chn_atlas_panorama_merged_02_dfa.tga` | 794.8 КБ | Панорама/дальний фон (0.80 МБ). |
| `textures_android/chn_tile_asphalt_d_df.tga` | 4.32 МБ | **Дорога:** асфальт D (4.32 МБ). |
| `textures_android/chn_atlas_asphalt_a_df.tga` | 3.63 МБ | **Дорога:** атлас асфальта A (3.63 МБ). |
| `textures_android/chn_atlas_asphalt_b_df.tga` | 3.35 МБ | **Дорога:** атлас асфальта B (3.35 МБ). |
| `textures_android/chn_tile_asphalt_c_df.tga` | 3.26 МБ | **Дорога:** асфальт C (3.26 МБ). |
| `textures_android/chn_atlas_asphalt_decals_dfa.tga` | 847.5 КБ | Дорожные декали/разметка (0.85 МБ). |
| `textures_android/chn_atlas_veg_alphas01_dfa.tga` | 3.99 МБ | **Растительность:** бамбук/кроны/листва с alpha (3.99 МБ). |
| `textures_android/chn_atlas_veg_trunks01_df.tga` | 182.1 КБ | Стволы бамбука/деревьев (0.18 МБ). |
| `textures_android/chn_prop_dragon_df.tga` | 233.0 КБ | **Landmark:** атлас дракона, 512² (просмотрено). |
| `textures_android/chn_prop_dragon_nm.tga` | 285.0 КБ | Нормал-карта дракона (0.29 МБ). |
| `textures_android/chn_prop_statuea_df.tga` | 717.7 КБ | Статуя A (0.72 МБ); также `chn_prop_statueb_df.tga` 0.19 МБ. |
| `textures_android/chn_prop_greatwall_low.tga` | 189.9 КБ | Великая стена, low-LOD текстура (0.19 МБ). |
| `textures_android/chn_area_06_temple_low.tga` | 1.05 МБ | Храм зоны 06, low-LOD (1.05 МБ). |
| `textures_android/chn_atlas_temple01_df.tga` | 251.5 КБ | Атлас храма 01 (0.25 МБ). |
| `textures_android/chn_atlas_house_01_df.tga` | 218.3 КБ | Атлас домов (0.22 МБ). |
| `textures_android/chn_prop_break_templefront_total_df.tga` | 865.9 КБ | Фасад храма (0.87 МБ). |
| `textures_android/chn_paper_lantern_df.tga` | 70.6 КБ | Бумажные фонари (0.071 МБ). |
| `models/chn_area_11_villagea_levelshapes.pig` | 732.1 КБ | Деревня A: геометрия (0.73 МБ). |
| `models/chn_area_11_villageb_levelshapes.pig` | 524.5 КБ | Деревня B: геометрия (0.53 МБ). |
| `models/chn_area_11_villagea_props.pig` | 472.4 КБ | Деревня A: пропсы, 25.6k v / 16.4k tris, 5 материалов. |
| `models/chn_area_11_bigbridge_props.pig` | 146.5 КБ | Большой мост: пропсы (0.15 МБ). |
| `models/chn_area_06_temple_low.pig` | 42.9 КБ | Храм зоны 06, low-LOD. |
| `models/chn_landmark_bigstatue_a.pig` | 73.9 КБ | Статуя: 2.0k v / 3.4k tris, 1 материал. |
| `models/chn_prop_dragon_c.pig` | 73.8 КБ | Дракон (вариант C); текущий `parse_pig` падает. |
| `models/chn_prop_dragon.pig` | 73.5 КБ | Дракон; текущий `parse_pig` падает (см. ограничения). |
| `models/chn_paper_lantern_all.pig` | 63.7 КБ | Фонари (0.064 МБ). |
| `models/chn_prop_break_templeentrance.pig` | 8.38 КБ | Разрушаемый вход храма (0.008 МБ). |
| `models/chn_prop_break_bamboo_01.pig` | 7.21 КБ | Разрушаемый бамбук 01 (0.007 МБ; есть `_02`). |

**Что вытащить:** Небо `chn_sky_01`, асфальт A–D, бамбук/листва, атласы дракона/статуй/храма/домов, деревни A/B и `chn_landmark_bigstatue_a`. Дракона (`chn_prop_dragon*.pig`) надо чинить парсером.

### Дубай / UAE (`dub` / `dubai_track`)

Самый «тяжёлый» по моделям биом: 230 PIG (32.4 МБ), 217 текстур base (114.8 МБ) + 16 alpha. Небоскрёбы Jumeirah, отель-парус, мечеть, аквариум, вертолёт, катера, верблюды, 32 асфальтовых PIG.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/dub_skybox4.tga` | 1.31 МБ | **Небо:** KTY11 1024², голубое небо (просмотрено). |
| `textures_android/dub_cubemap.tga` | 262.3 КБ | Кубмапа отражений (0.26 МБ; есть `dub_cubemap2.tga` 0.26 МБ). |
| `textures_android/dub_atlas_panorama_dfa.tga` | 1.08 МБ | **Панорама:** атлас дальнего плана (1.08 МБ). |
| `textures_android/dub_atlas_asphalt_a_df.tga` | 3.85 МБ | **Дорога:** атлас асфальта A (3.85 МБ). |
| `textures_android/dub_atlas_asphalt_b_df.tga` | 3.33 МБ | **Дорога:** атлас асфальта B (3.33 МБ). |
| `textures_android/dub_atlas_asphalt_c_df.tga` | 3.69 МБ | **Дорога:** атлас асфальта C (3.69 МБ). |
| `textures_android/dub_atlas_asphalt_decals_a_df.tga` | 3.59 МБ | Дорожные декали A (3.59 МБ; есть `_b` 0.81 МБ). |
| `textures_android/dub_prop_jumeirahbigbuildings_df.tga` | 203.3 КБ | **Landmark:** фасады больших башен Jumeirah, 512² (просмотрено). |
| `textures_android/dub_prop_jumeirahsmallbuildings_df.tga` | 203.1 КБ | Малые здания Jumeirah (0.20 МБ). |
| `textures_android/dub_prop_jumeirahmosque_df.tga` | 223.5 КБ | Мечеть (0.22 МБ). |
| `textures_android/dub_prop_camel_df.tga` | 195.6 КБ | Верблюд (0.20 МБ). |
| `textures_android/dub_prop_chopper_df.tga` | 239.2 КБ | Вертолёт (0.24 МБ). |
| `textures_android/dub_atlas_city_a_df.tga` | 229.4 КБ | Атлас города A (0.23 МБ; есть `_b` 0.25 МБ). |
| `textures_android/dub_atlas_vegetation_dfa.tga` | 1.01 МБ | **Растительность:** пальмы/кусты (1.01 МБ). |
| `textures_android/dub_atlas_aquariumveget_dfa.tga` | 1.05 МБ | Растительность аквариума (1.05 МБ). |
| `textures_android/dub_atlas_aquariumrocks_df.tga` | 732.4 КБ | Скалы аквариума (0.73 МБ). |
| `textures_android/dub_atlas_aquariumbigfish_df.tga` | 209.3 КБ | Крупная рыба аквариума (0.21 МБ). |
| `textures_android/dub_lm_area_01_buildings.tga` | 1.01 МБ | Лайтмап зоны 01 (1.01 МБ) — **не diffuse**; всего 57 `lm_*` (51.4 МБ). |
| `models/dub_aquariumterrain.pig` | 1.04 МБ | Аквариум: террейн (1.04 МБ). |
| `models/dub_race_00.pig` | 765.7 КБ | Главная геометрия трассы (0.77 МБ). |
| `models/dub_area_06_levelshapes_lb.pig` | 751.7 КБ | Level shapes зоны 06 (0.75 МБ). |
| `models/dub_area_10_details.pig` | 745.5 КБ | Детали зоны 10 (0.75 МБ). |
| `models/dub_area_03_levelshapes_lb.pig` | 596.3 КБ | Level shapes зоны 03: 32.6k v / 18.9k tris, 19 материалов. |
| `models/dub_area_05_mall.pig` | 361.3 КБ | Торговый центр (0.36 МБ; входы `mallentrancea/b`). |
| `models/dub_highway_01.pig` | 160.0 КБ | Шоссе (0.16 МБ). |
| `models/dub_shark.pig` | 40.5 КБ | Акула (0.041 МБ; есть `dub_ray.pig` 0.012 МБ). |
| `models/dub_prop_chopper.pig` | 49.9 КБ | Вертолёт (0.050 МБ); текущий `parse_pig` падает. |
| `models/dub_prop_speedboat.pig` | 34.3 КБ | Катер (0.034 МБ). |
| `models/dub_bridge_flags.pig` | 17.3 КБ | Флаги на мосту (0.017 МБ). |
| `models/dub_panorama.pig` | 11.6 КБ | Панорама (0.012 МБ). |

**Что вытащить:** Асфальт A–C, небо `dub_skybox4`, Jumeirah/мечеть/катер/верблюд, аквариум, `dub_area_03_levelshapes_lb` и `dub_panorama`. `lm_area_*` — лайтмапы.

### Французская Гвиана (`guy` / `guiana_track`)

Космодром среди джунглей: шаттл, Ariane 5, crawler, ангары, стартовый стол, тропическая растительность (73 vegetation-PIG), лагуна. 214 PIG (17.3 МБ), 136 текстур base (132.4 МБ) + 18 alpha.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/guy_skybox.tga` | 1.28 МБ | **Небо:** скайбокс Гвианы, KTY11 1024² (1.28 МБ; декодировано). |
| `textures_android/guy_skybox_rfx.tga` | 314.8 КБ | RFX/облака для неба (0.32 МБ). |
| `textures_android/guy_panorama_01_dfa.tga` | 979.6 КБ | **Панорама:** дальний план (0.98 МБ). |
| `textures_android/fx_hdri_bright.tga` | 12.9 КБ | HDRI-засветка `fx_hdri_bright/dark` — используется в `mon_hdri.pig` и, вероятно, в космодроме (13 КБ). |
| `textures_android/guy_atlas_asphalt_01_df.tga` | 3.43 МБ | **Дорога:** атлас асфальта 01 (3.43 МБ). |
| `textures_android/guy_atlas_asphalt_02_df.tga` | 3.88 МБ | **Дорога:** атлас асфальта 02 (3.88 МБ). |
| `textures_android/guy_atlas_asphalt_decals_dfa.tga` | 826.6 КБ | Дорожные декали (0.83 МБ; есть `_02` 0.75 МБ). |
| `textures_android/guy_prop_spaceshuttle_df.tga` | 1.14 МБ | **Landmark:** шаттл, 1024² (просмотрено). |
| `textures_android/guy_prop_ariane5_df.tga` | 1.12 МБ | Ракета Ariane 5 (1.12 МБ; есть `ariane4` 1.01 МБ). |
| `textures_android/guy_prop_crawlerfull_df.tga` | 1.08 МБ | Гусеничный транспортёр (1.08 МБ). |
| `textures_android/guy_prop_crawlerwheels_df.tga` | 1.06 МБ | Колёса/гусеницы транспортёра (1.06 МБ). |
| `textures_android/guy_prop_transporttrailer_df.tga` | 1.17 МБ | Транспортный трейлер (1.17 МБ). |
| `textures_android/guy_prop_dishbig_df.tga` | 954.5 КБ | Большая антенна (0.95 МБ). |
| `textures_android/guy_prop_aircraft_df.tga` | 996.0 КБ | Самолёт (1.00 МБ). |
| `textures_android/guy_prop_vines_dfa.tga` | 1.18 МБ | **Джунгли:** лианы с alpha (1.18 МБ). |
| `textures_android/guy_prop_jungle_rocks_df.tga` | 767.8 КБ | Скалы джунглей (0.77 МБ; есть `_b` 0.76 МБ). |
| `textures_android/guy_tile_hangarground_df.tga` | 757.1 КБ | **Космодром:** пол ангара (0.76 МБ). |
| `textures_android/guy_tile_concreteroad_df.tga` | 699.9 КБ | Бетонная дорога (0.70 МБ; alpha-пара 0.82 МБ). |
| `models/guy_rfx_levelshapes.pig` | 525.0 КБ | Level shapes/RFX (0.53 МБ). |
| `models/guy_area_04_props.pig` | 401.6 КБ | Пропсы зоны 04 (0.40 МБ). |
| `models/guy_area_03_interiora_props.pig` | 373.6 КБ | Интерьер космодрома A: пропсы (0.37 МБ). |
| `models/guy_area_05a_props.pig` | 327.0 КБ | Пропсы зоны 05a (0.33 МБ). |
| `models/guy_prop_crawler.pig` | 303.7 КБ | Транспортёр: 0.30 МБ (есть `_low` 0.011 МБ). |
| `models/guy_prop_spaceshuttle.pig` | 78.7 КБ | Шаттл: 3.1k v / 3.9k tris, 1 материал. |
| `models/guy_prop_ariane5.pig` | 68.5 КБ | Ariane 5: 0.069 МБ. |
| `models/guy_prop_dish.pig` | 12.7 КБ | Антенна: 0.013 МБ. |
| `models/guy_prop_break_glass_door.pig` | 5.59 КБ | Разрушаемая стеклянная дверь (0.006 МБ). |
| `models/guy_lagoon.pig` | 2.28 КБ | Лагуна (0.002 МБ). |

**Что вытащить:** Шаттл/Ariane 5/crawler + их текстуры, `guy_skybox`, асфальт 01/02, лианы, джунглевые скалы. Модели компактные — `guy_prop_spaceshuttle.pig` 79 КБ, `guy_prop_crawler.pig` 304 КБ.

### Исландия (`ice` / `iceland_track`)

Ледники, чёрные скалы, церковь, деревня, маяк, гейзеры, порт, туннели. 189 PIG (13.8 МБ), 139 текстур base (91.2 МБ) + 47 alpha. Небо — отдельными `sky_iceland*.tga` в корне `textures_android/`.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/sky_iceland.tga` | 1.30 МБ | **Небо:** KTY11 1024² (декодировано), применяется вместе с `sky_iceland_rfx.tga` (0.33 МБ). |
| `textures_android/ice_panoramas_df.tga` | 1.04 МБ | **Панорама:** 1.04 МБ (есть `ice_panoramas2_df.tga` 1.01 МБ). |
| `textures_android/ice_atlas_asphalt_snow_df.tga` | 3.32 МБ | **Дорога:** зимний асфальт/снег (3.32 МБ). |
| `textures_android/ice_atlas_asphalt_04_df.tga` | 3.32 МБ | **Дорога:** асфальт 04 (3.32 МБ). |
| `textures_android/ice_atlas_asphalt_mud_df.tga` | 3.30 МБ | **Дорога:** грязь/асфальт (3.30 МБ). |
| `textures_android/ice_atlas_asphalt_canyon_df.tga` | 3.07 МБ | **Дорога:** асфальт каньона (3.07 МБ). |
| `textures_android/ice_atlas_vegetation_dfa.tga` | 4.19 МБ | **Растительность:** мхи/трава/кусты с alpha (4.19 МБ). |
| `textures_android/ice_atlas_trees_dfa.tga` | 274.1 КБ | Карликовые деревья/кусты (0.27 МБ). |
| `textures_android/ice_atlas_rocks_df.tga` | 840.4 КБ | Атлас скал (0.84 МБ). |
| `textures_android/ice_land_snowbasic_df.tga` | 1.28 МБ | Снежный ландшафт (1.28 МБ; есть `ice_land_mountainsnow_df.tga` 0.98 МБ, `ice_land_rocksnow_df.tga` 0.89 МБ). |
| `textures_android/ice_tile_cliff_black_df.tga` | 773.6 КБ | Тайл чёрного клиффа (0.77 МБ). |
| `textures_android/ice_tile_snow_01_df.tga` | 733.0 КБ | Тайл снега (0.73 МБ). |
| `textures_android/ice_prop_house_village_df.tga` | 830.1 КБ | **Здания:** дома деревни (0.83 МБ). |
| `textures_android/ice_prop_church_df.tga` | 742.7 КБ | **Landmark:** церковь, 1024² (просмотрено). |
| `textures_android/ice_prop_lighthouse_df.tga` | 789.7 КБ | Маяк (0.79 МБ). |
| `textures_android/ice_prop_snowbridge_df.tga` | 802.2 КБ | Снежный мост (0.80 МБ). |
| `textures_android/ice_prop_geyser_df.tga` | 186.4 КБ | Гейзер (0.19 МБ; normal — `ice_prop_geyser_nm.tga` 0.31 МБ). |
| `textures_android/ice_prop_rocks_iceland_df.tga` | 774.8 КБ | Исландские скалы (0.78 МБ). |
| `textures_android/ice_prop_dead_tree_dfa.tga` | 258.1 КБ | Сухое дерево (0.26 МБ). |
| `textures_android/ice_prop_flathouse_df.tga` | 201.8 КБ | Плоский дом/ferma (0.20 МБ). |
| `models/ice_rfx_mesh.pig` | 664.8 КБ | RFX-меш (0.66 МБ). |
| `models/ice_zone06_harbour.pig` | 375.5 КБ | Порт зоны 06: 20.5k v / 14.6k tris, 18 материалов. |
| `models/ice_bigtunnelsnow.pig` | 373.3 КБ | Большой снежный туннель (0.37 МБ). |
| `models/ice_smalltunnel.pig` | 332.6 КБ | Малый туннель (0.33 МБ). |
| `models/ice_town.pig` | 280.9 КБ | Городок: 14.6k v / 10.2k tris, 8 материалов. |
| `models/ice_bigtunneloasis.pig` | 267.1 КБ | Туннель-оазис (0.27 МБ). |
| `models/ice_prop_geyser_all.pig` | 73.6 КБ | Гейзеры (0.074 МБ). |
| `models/ice_prop_flyballoons.pig` | 45.9 КБ | Воздушные шары (0.046 МБ). |

**Что вытащить:** Небо `sky_iceland`, зимний асфальт, церковь/деревня/маяк/снежный мост, `ice_town` и `ice_zone06_harbour`; для ландшафта — `ice_land_*`, `ice_tile_cliff_black`, `ice_atlas_rocks`.

### Лондон (`ldn2` / `london_track`)

Новый Лондон: 173 PIG (19.25 МБ), 25 `ldn2_trees_*` + bushes (0.98 МБ), 25 `ldn2_road_*`, 24 `ldn2_props_*` (~4.85 МБ), 25 зон `ldn2_area_*`. Текстур всего 61 base (59.5 МБ) + 1 alpha: **почти всё `lm_*` — лайтмапы**, собственных diffuse-атласов зданий в `ldn2_*` нет.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/ldn2_lm_area_21.tga` | 1.15 МБ | Лайтмап зоны 21, 1024² (1.15 МБ) — не diffuse. |
| `textures_android/ldn2_lm_background_buildings.tga` | 1.03 МБ | **Фон:** лайтмап фоновых зданий, 1024² (1.03 МБ). |
| `textures_android/ldn2_lm_props_07.tga` | 1.03 МБ | Лайтмап пропсов 07 (1.03 МБ). |
| `textures_android/ldn2_lm_area_13_extra.tga` | 1.06 МБ | Доп. лайтмап зоны 13 (1.06 МБ). |
| `textures_android/ldn2_river_reflection.tga` | 831.0 КБ | Отражение реки (0.83 МБ; alpha-пара 0.86 МБ). |
| `models/ldn2_area_10.pig` | 868.1 КБ | Крупнейшая зона: 0.87 МБ. |
| `models/ldn2_area_06.pig` | 787.2 КБ | Зона 06: 0.79 МБ. |
| `models/ldn2_area_05.pig` | 724.4 КБ | Зона 05: 0.72 МБ. |
| `models/ldn2_area_25.pig` | 656.1 КБ | Зона 25: 0.66 МБ. |
| `models/ldn2_props_25.pig` | 429.7 КБ | Пропсы 25: 21.8k v / 22.6k tris, 11 материалов (крупнейший props). |
| `models/ldn2_props_20.pig` | 393.8 КБ | Пропсы 20: 0.39 МБ. |
| `models/ldn2_props_15.pig` | 382.0 КБ | Пропсы 15: 0.38 МБ. |
| `models/ldn2_background_01.pig` | 254.8 КБ | Фоновые здания 01: 9.6k v / 9.0k tris, 7 материалов. |
| `models/ldn2_trees_02_l.pig` | 76.4 КБ | Деревья 02_l: 0.076 МБ. |
| `models/ldn2_trees_21.pig` | 68.9 КБ | Деревья 21: 0.069 МБ. |
| `models/ldn2_road_12.pig` | 97.6 КБ | Дорога 12: 0.098 МБ. |
| `models/ldn2_reflection_river.pig` | 108.1 КБ | Отражение реки: 0.108 МБ. |

**Что вытащить:** Диффузы Лондона берите из legacy-набора `ldn_*`/`lnd_*` ниже (Big Ben, Tower Bridge, Buckingham Palace, London Eye, улицы, кирпич), а `ldn2_lm_*` — только как лайтмапы/карты освещения. Геометрия — `ldn2_area_10/06/05`, `ldn2_props_25`, `ldn2_trees_*`, `ldn2_road_*`.

### Монако (`mon` / `monaco_track`)

Самый компактный биом: 68 PIG (5.24 МБ), 54 текстуры base (34.46 МБ) + 34 alpha. Здания/набережная/скалы/лодки/туннели; 6 `*_buildings.pig`, 6 `*_concrete.pig`, 5 `mon_tunnels_*`. **Своего скайбокса-текстуры нет:** `models/mon_skybox.pig` и `mon_skybox_refl.pig` ссылаются на `textures_android/bar_skybox.tga`; `mon_hdri.pig` — на `fx_hdri_dark/bright.tga`.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/bar_skybox.tga` | 5.20 МБ | **Небо (фактически):** `mon_skybox.pig` → `bar_skybox.tga` (5.20 МБ, 2048²). |
| `textures_android/fx_hdri_dark.tga` | 14.0 КБ | HDRI-засветка Монако (`mon_hdri.pig` → `fx_hdri_dark/bright.tga`, 13–14 КБ). |
| `textures_android/mon_buildings01.tga` | 3.58 МБ | **Здания:** атлас зданий 01 (3.58 МБ). |
| `textures_android/mon_buildings_02.tga` | 3.51 МБ | **Здания:** атлас зданий 02 (3.51 МБ). |
| `textures_android/mon_asphalt01.tga` | 761.4 КБ | **Дорога:** асфальт 01 (0.76 МБ). |
| `textures_android/mon_asphalt02.tga` | 768.1 КБ | **Дорога:** асфальт 02 (0.77 МБ). |
| `textures_android/mon_asphalt_stuffs.tga` | 929.7 КБ | Сборный атлас асфальта/обочин (0.93 МБ). |
| `textures_android/mon_villageroad.tga` | 814.0 КБ | Деревенская дорога (0.81 МБ). |
| `textures_android/mon_parkroad.tga` | 807.8 КБ | Парковая дорога (0.81 МБ). |
| `textures_android/mon_asphalt_signs.tga` | 760.3 КБ | Дорожные знаки/разметка (0.76 МБ). |
| `textures_android/mon_boat.tga` | 1.18 МБ | Лодки/яхты (1.18 МБ). |
| `textures_android/mon_vegalpha.tga` | 1.04 МБ | **Растительность:** кроны/кусты с alpha (1.04 МБ). |
| `textures_android/mon_decal_veg01_df.tga` | 965.5 КБ | Декали растительности 01 (0.97 МБ; есть `_02` 1.02 МБ). |
| `textures_android/mon_propnsign.tga` | 983.9 КБ | Пропсы/знаки (0.98 МБ). |
| `textures_android/mon_props_rocks01_df.tga` | 745.2 КБ | Скалы 01 (0.75 МБ; есть `rocks02/03` 0.75/0.76 МБ). |
| `textures_android/mon_refl_sea_df.tga` | 217.0 КБ | Отражение моря (0.22 МБ). |
| `textures_android/mon_grass.tga` | 889.6 КБ | Трава (0.89 МБ). |
| `textures_android/mon_background.tga` | 887.0 КБ | Фон (0.89 МБ). |
| `models/mon_area_03_concrete.pig` | 446.5 КБ | Бетон зоны 03: 0.45 МБ (крупнейшая модель). |
| `models/mon_area_05_concrete.pig` | 413.2 КБ | Бетон зоны 05: 0.41 МБ. |
| `models/mon_area_05_buildings.pig` | 404.3 КБ | Здания зоны 05: 26.6k v / 12.5k tris, 2 материала. |
| `models/mon_area_04_concrete.pig` | 385.6 КБ | Бетон зоны 04: 0.39 МБ. |
| `models/mon_area_06_buildings.pig` | 322.9 КБ | Здания зоны 06: 0.32 МБ. |
| `models/mon_area_06_props.pig` | 222.3 КБ | Пропсы зоны 06: 0.22 МБ. |
| `models/mon_tunnels_concrete.pig` | 75.6 КБ | Туннели, бетон (0.076 МБ; есть `mon_tunnels_road.pig` 0.046 МБ). |
| `models/mon_sea_refl.pig` | 41.7 КБ | Отражение моря (0.042 МБ). |
| `models/mon_skybox.pig` | 3.89 КБ | Геометрия скайбокса (0.004 МБ, 177 v / 240 tris, материал `bar_skybox.tga`). |

**Что вытащить:** `mon_buildings01/02`, асфальт/дороги, лодки, `mon_vegalpha`; небо — из `bar_skybox.tga`, не искать `mon_skybox.tga`. Модели — `mon_area_05_buildings`, `mon_area_03/05_concrete`, `mon_area_06_props`.

### Невада (`nev` / `nevada_desert_track`)

Пустыня/каньоны/дамба/мосты/свалка/открытый рудник. 189 PIG (15.87 МБ), 145 текстур base (84.63 МБ) + 22 alpha. Небо — `sky_nevada*.tga` в корне `textures_android/`.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/sky_nevada.tga` | 1.31 МБ | **Небо:** KTY11 1024² (декодировано), вместе с `sky_nevada_rfx.tga` (0.32 МБ). |
| `textures_android/nev_panoramas_dfa.tga` | 1.07 МБ | **Панорама:** 1.07 МБ (есть `nev_panoramas2_df.tga` 1.01 МБ). |
| `textures_android/nev_atlas_asphalt_d_df.tga` | 3.21 МБ | **Дорога:** атлас асфальта D (3.21 МБ). |
| `textures_android/nev_atlas_asphalt_a_df.tga` | 2.87 МБ | **Дорога:** атлас асфальта A (2.87 МБ). |
| `textures_android/nev_atlas_asphalt_b_df.tga` | 2.86 МБ | **Дорога:** атлас асфальта B (2.86 МБ). |
| `textures_android/nev_atlas_asphalt_c_df.tga` | 2.85 МБ | **Дорога:** атлас асфальта C (2.85 МБ). |
| `textures_android/nev_atlas_asphalt_d_decals_dfa.tga` | 3.15 МБ | Дорожные декали D (3.15 МБ). |
| `textures_android/nev_prop_mexicanhouses_df.tga` | 203.3 КБ | **Здания:** мексиканские дома, 512² (просмотрено). |
| `textures_android/nev_prop_cottage_df.tga` | 200.9 КБ | Коттедж (0.20 МБ). |
| `textures_android/nev_prop_destroyedhouses_df.tga` | 196.0 КБ | Разрушенные дома (0.20 МБ). |
| `textures_android/nev_prop_rocks_desertset01_df.tga` | 239.4 КБ | **Скалы:** пустынный набор 01 (0.24 МБ; есть `set02` 0.19 МБ). |
| `textures_android/nev_prop_rocks_desertcluster_df.tga` | 236.2 КБ | Пустынный кластер скал (0.24 МБ). |
| `textures_android/nev_prop_rocks_commonset_df.tga` | 756.3 КБ | Общий набор скал/камней (0.76 МБ). |
| `textures_android/nev_atlastrees_df.tga` | 1.08 МБ | **Растительность:** атлас деревьев (1.08 МБ). |
| `textures_android/nev_atlas_vegetation_dfa.tga` | 965.3 КБ | Кусты/трава 01 (0.97 МБ; есть `2` 0.92 МБ). |
| `textures_android/nev_tile_bridgebig_concrete01.tga` | 181.3 КБ | Бетон большого моста (0.18 МБ). |
| `textures_android/nev_lm_dam1.tga` | 966.9 КБ | Лайтмап дамбы 01 (0.97 МБ) — не diffuse. |
| `textures_android/nev_lm_bigbridge.tga` | 925.9 КБ | Лайтмап большого моста (0.93 МБ) — не diffuse. |
| `models/nev_race_08_props.pig` | 471.9 КБ | Пропсы трассы 08 (0.47 МБ). |
| `models/nev_openmine.pig` | 362.8 КБ | Рудник: 22.2k v / 11.8k tris, 6 материалов. |
| `models/nev_dam_levelshapes02.pig` | 338.1 КБ | Дамба, геометрия 02 (0.34 МБ; есть `01` 0.28 МБ, `03` 0.14 МБ). |
| `models/nev_smallbridge.pig` | 316.3 КБ | Малый мост: 17.2k v / 13.3k tris, 3 материала. |
| `models/nev_scrapyard.pig` | 219.5 КБ | Свалка (0.22 МБ). |
| `models/nev_bigbridge_trucks.pig` | 213.7 КБ | Грузовики на большом мосту (0.21 МБ). |
| `models/nev_bigbridge.pig` | 192.1 КБ | Большой мост (0.19 МБ; есть `_low` 0.11 МБ). |
| `models/nev_dam_low.pig` | 189.8 КБ | Дамба, low-LOD (0.19 МБ). |
| `models/nev_airplane.pig` | 180.0 КБ | Самолёт (0.18 МБ). |

**Что вытащить:** Небо `sky_nevada`, асфальт A–D, мексиканские дома/коттеджи, скалы, кактусы/деревья; модели — `nev_openmine`, `nev_smallbridge`, `nev_bigbridge`, `nev_dam_*`. `lm_*` — лайтмапы.

### Сан-Франциско (`san` / `san_francisco_track`)

Самый тяжёлый по объёму PIG: 213 моделей / 45.5 МБ; 205 текстур base (102.6 МБ) + 70 alpha. Авианосец, линкор, подлодка, ангары, военный транспорт, мост, офисные здания, интерьеры. **Важно:** `san_sky_01.tga` — не KTY11, а PVR3 1024×1024 (4.19 МБ), `decode_kty` его не декодирует.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/san_sky_01.tga` | 4.19 МБ | **Небо:** PVR3 (не KTY11; 1024×1024 RGBA, 4.19 МБ) — нужен отдельный PVR3-декодер/raw RGBA; в превью не декодировалось. |
| `textures_android/san_atlas_panorama_01.tga` | 850.7 КБ | **Панорама:** атлас 01 (0.85 МБ; есть `_02` 0.75 МБ). |
| `textures_android/san_atlas_asphalt_a_df.tga` | 3.77 МБ | **Дорога:** атлас асфальта A (3.77 МБ). |
| `textures_android/san_atlas_asphalt_b_df.tga` | 3.10 МБ | **Дорога:** атлас асфальта B (3.10 МБ). |
| `textures_android/san_atlas_asphalt_c_df.tga` | 3.49 МБ | **Дорога:** атлас асфальта C (3.49 МБ). |
| `textures_android/san_tile_aircraftcarrier_asphalt_01_df.tga` | 849.3 КБ | Взлётная палуба авианосца (0.85 МБ). |
| `textures_android/san_prop_battleship_01_df.tga` | 886.1 КБ | **Landmark:** линкор, 1024² (просмотрено). |
| `textures_android/san_prop_battleship_02_dfa.tga` | 813.6 КБ | Линкор, вторая часть (0.81 МБ). |
| `textures_android/san_atlas_hangar_marine_df.tga` | 1.06 МБ | Морской ангар (1.06 МБ). |
| `textures_android/san_atlas_props_milvehicule_mk.tga` | 1.24 МБ | Военный транспорт, mask-атлас (1.24 МБ; есть `_dfa` 0.87 МБ). |
| `textures_android/san_atlas_bridge_dfa.tga` | 835.7 КБ | Мост (0.84 МБ). |
| `textures_android/san_prop_jet01_df.tga` | 294.9 КБ | Истребитель (0.30 МБ; есть `_nm` 0.20 МБ). |
| `textures_android/san_prop_helicopter_grey_df.tga` | 261.2 КБ | Вертолёт (0.26 МБ). |
| `textures_android/san_prop_submarine_dfa.tga` | 240.4 КБ | Подлодка (0.24 МБ). |
| `textures_android/san_prop_bunker_dfa.tga` | 205.6 КБ | Бункер (0.21 МБ; есть `_02` 0.21 МБ). |
| `textures_android/san_prop_anchor_df.tga` | 203.0 КБ | Якорь (0.20 МБ). |
| `textures_android/san_atlas_officebuildings_df.tga` | 219.9 КБ | Офисные здания (0.22 МБ). |
| `textures_android/san_prop_buildings_df.tga` | 222.2 КБ | Здания (0.22 МБ). |
| `textures_android/san_prop_monument.tga` | 253.0 КБ | Монумент (0.25 МБ). |
| `models/san_area_10_interior_details.pig` | 3.15 МБ | Интерьеры зоны 10, детали: 3.15 МБ. |
| `models/san_area_03_details_b.pig` | 2.54 МБ | Детали зоны 03 b: 2.54 МБ (есть `details` 2.29 МБ, `details_a` 1.81 МБ). |
| `models/san_area_03_levelshapes.pig` | 1.77 МБ | Level shapes зоны 03: 26.6k v / 18.1k tris, 20 материалов. |
| `models/san_area_01_carrier_levelshapes.pig` | 1.55 МБ | Авианосец, level shapes: 1.55 МБ. |
| `models/san_area_10_interior_levelshapes.pig` | 1.32 МБ | Интерьеры зоны 10: 1.32 МБ. |
| `models/san_area_01_carrier_details.pig` | 708.6 КБ | Авианосец, детали: 0.71 МБ. |
| `models/san_panorama.pig` | 610.6 КБ | Панорама: 0.61 МБ. |
| `models/san_prop_jet01.pig` | 102.9 КБ | Истребитель: 5.5k v / 5.5k tris, 1 материал. |
| `models/san_prop_break_radar.pig` | 51.4 КБ | Радар break-prop (0.051 МБ). |
| `models/san_warehouse_sliding_doorb.pig` | 129.9 КБ | Сдвижная дверь склада (0.13 МБ). |
| `models/san_prop_zeppelin01.pig` | 19.6 КБ | Дирижабль (0.020 МБ). |

**Что вытащить:** Асфальт A–C, линкор/авианосец/истребитель/подлодка, ангар, офисные здания, мост; модели — `san_prop_jet01`, `san_area_03_levelshapes`, `san_area_01_carrier_levelshapes`, `san_panorama`. Небо требует PVR3-пути.

### Токио (`tok` / `neo_tokyo`)

Ночной мегаполис: 252 PIG (21.02 МБ), 293 текстуры base (121.58 МБ) + 27 alpha. Tokyo Tower, Skytree, Roppongi Hills, Shinjuku Park Tower, Cocoon, правительственное здание, меха, торговый центр, поезда, сакура, торговые автоматы.

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/tok_skybox.tga` | 5.15 МБ | **Небо:** KTY11 2048², ночное небо (просмотрено); `tok_skybox_rfx.tga` 1.11 МБ, `tok_skybox_reflect.tga` 0.068 МБ. |
| `textures_android/tok_lm_zone_30_31_32.tga` | 5.13 МБ | Лайтмап зон 30–32 (5.13 МБ) — не diffuse; ещё 11 `tok_lm_zone_*` (3.35–5.12 МБ). |
| `textures_android/tok_atlas_asphalt_df.tga` | 3.52 МБ | **Дорога:** атлас асфальта (3.52 МБ; normal — `tok_atlas_asphalt_nm.tga` 1.28 МБ). |
| `textures_android/tok_prop_mecha_df.tga` | 1.14 МБ | **Landmark:** меха, 1024² (просмотрено); также `_nm` 0.28 МБ, `_spec` 0.30 МБ, `_foot_*` 0.26 МБ. |
| `textures_android/tok_prop_tree_df.tga` | 1.05 МБ | **Растительность:** деревья/сакура (1.05 МБ; `_nm` 0.30 МБ). |
| `textures_android/tok_prop_park_alpha_dfa.tga` | 1.05 МБ | Парковая листва с alpha (1.05 МБ). |
| `textures_android/tok_prop_break_vendingmachine_df.tga` | 1.08 МБ | Торговый автомат (1.08 МБ). |
| `textures_android/tok_tier3_buidling_tokyotower_df.tga` | 317.6 КБ | Tokyo Tower (в имени OBB `buidling`), 0.32 МБ. |
| `textures_android/tok_tier3_buildings_shinjukuparktower_df.tga` | 293.7 КБ | Shinjuku Park Tower (0.29 МБ). |
| `textures_android/tok_tier3_building_roppongihills_df.tga` | 231.7 КБ | Roppongi Hills (0.23 МБ). |
| `textures_android/tok_tier3_buidling_cocoontree.tga` | 230.2 КБ | Cocoon Tower (0.23 МБ). |
| `textures_android/tok_tier3_buidling_government.tga` | 200.5 КБ | Правительственное здание (0.20 МБ). |
| `textures_android/tok_building_hosha02_df.tga` | 294.0 КБ | Здание Hosha 02 (0.29 МБ; есть `hosha01/03`). |
| `textures_android/tok_building_01_df.tga` | 245.1 КБ | Здание 01 (0.25 МБ). |
| `textures_android/tok_harbourbuildings_df.tga` | 241.3 КБ | Портовые здания (0.24 МБ). |
| `textures_android/tok_prop_shops_df.tga` | 237.6 КБ | Магазины (0.24 МБ). |
| `textures_android/tok_prop_trafficpannelsa_df.tga` | 240.5 КБ | Дорожные панели/знаки (0.24 МБ). |
| `textures_android/tok_tile_shinjuku02_df.tga` | 258.8 КБ | Тайл Синдзюку (0.26 МБ). |
| `models/tok_zone_06_07_08_levelshapes.pig` | 1.21 МБ | Level shapes зон 06–08: 1.21 МБ (крупнейшая геометрия). |
| `models/tok_zone_35_36_01_levelshapes.pig` | 1.06 МБ | Level shapes зон 35–36/01: 1.06 МБ. |
| `models/tok_zone_22_props.pig` | 913.9 КБ | Пропсы зоны 22: 50.1k v / 34.8k tris, 5 материалов. |
| `models/tok_shoppingmall_details.pig` | 242.9 КБ | Торговый центр, детали (0.24 МБ). |
| `models/tok_prop_mecha.pig` | 214.1 КБ | Меха: 0.21 МБ. |
| `models/tok_shoppingmall_levelshapes.pig` | 152.4 КБ | Торговый центр, геометрия (0.15 МБ). |
| `models/tok_train01.pig` | 58.4 КБ | Поезд 01 (0.058 МБ; есть `train02` 0.023 МБ, `train03` 0.059 МБ). |
| `models/tok_tier3_building_goverment.pig` | 15.0 КБ | Government Building: 0.015 МБ. |
| `models/tok_tier3_building_tokyotower.pig` | 13.3 КБ | Tokyo Tower: 1.1k v / 672 tris, 2 материала. |
| `models/tok_tier3_building_skytree.pig` | 12.3 КБ | Skytree: 0.012 МБ. |
| `models/tok_tier3_building_roppongihills.pig` | 11.2 КБ | Roppongi Hills: 0.011 МБ. |
| `models/tok_tier3_building_shinjukuparktower.pig` | 7.14 КБ | Shinjuku Park Tower: 0.007 МБ. |
| `models/tok_tier3_building_cocoon.pig` | 6.29 КБ | Cocoon: 0.006 МБ. |
| `models/tok_prop_break_tree_pink.pig` | 23.7 КБ | Сакура break-prop (0.024 МБ; `tree_green` 0.024 МБ). |
| `models/tok_zone_09_ferriswheel_anim.pig` | 50.1 КБ | Колесо обозрения (0.050 МБ). |

**Что вытащить:** Небо `tok_skybox`, асфальт, меха, деревья/сакура, Tokyo Tower/Skytree/Roppongi/Shinjuku/Cocoon, здания Hosha, поезда, торговый центр и `tok_zone_22_props`. `tok_lm_zone_*` — лайтмапы.

### Венеция (`ven` / `venice_track`)

Венеция: 58 PIG (11.64 МБ), 97 текстур base (158.74 МБ) + 23 alpha. Главный приз — `ven_landmark_zone_sm.pig` (1.25 МБ, 77.8k v / 53.2k tris, 22 материала) и плотный атлас `ven_lm_landmark_zone_sm.tga` 2048². GCD: `ven_lm_terrain_zone_*`/`ven_lm_asphalt_zone_*` (24 `lm_*`, 100.4 МБ) — лайтмапы; `ven_atlas_asphalt_03` в OBB нет (есть 01, 02, 04).

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/ven_skybox.tga` | 5.33 МБ | **Небо:** KTY11 2048², дневное небо (просмотрено). |
| `textures_android/ven_lm_landmark_zone_sm.tga` | 4.17 МБ | **Landmark:** плотный атлас/лайтмап фасадов и окон (San Marco и др.), 2048² (просмотрено) — ключевой атлас для landmarks. |
| `textures_android/ven_atlas_walls_01_df.tga` | 3.53 МБ | **Стены:** атлас стен 01 (3.53 МБ). |
| `textures_android/ven_atlas_walls_02_df.tga` | 3.31 МБ | **Стены:** атлас стен 02 (3.31 МБ). |
| `textures_android/ven_atlas_building_01_df.tga` | 880.4 КБ | Атлас зданий 01 (0.88 МБ; есть `_02` 0.85 МБ). |
| `textures_android/ven_atlas_statues_df.tga` | 792.4 КБ | Статуи (0.79 МБ). |
| `textures_android/ven_atlas_trees_01_dfa.tga` | 882.5 КБ | **Растительность:** деревья с alpha (0.88 МБ). |
| `textures_android/ven_atlas_sanmarco2.tga` | 808.1 КБ | Сан-Марко, вариант 2 (0.81 МБ; есть `ven_atlas_sanmarco.tga` 0.77 МБ). |
| `textures_android/ven_atlas_door_window_001.tga` | 862.8 КБ | Двери/окна 001 (0.86 МБ; есть `_002` 0.86 МБ). |
| `textures_android/ven_tillable_bricks_01.tga` | 743.1 КБ | Тайловый кирпич (0.74 МБ). |
| `textures_android/ven_atlas_asphalt_01.tga` | 3.41 МБ | **Дорога:** атлас асфальта/брусчатки 01 (3.41 МБ). |
| `textures_android/ven_atlas_asphalt_02.tga` | 3.24 МБ | **Дорога:** атлас асфальта 02 (3.24 МБ). |
| `textures_android/ven_atlas_asphalt_04.tga` | 3.35 МБ | **Дорога:** атлас асфальта 04 (3.35 МБ). |
| `textures_android/ven_prop_train_df.tga` | 1.08 МБ | Поезд/трамвай (1.08 МБ). |
| `textures_android/ven_prop_gantrysign_01_dfa.tga` | 1.07 МБ | Дорожные портальные знаки (1.07 МБ). |
| `textures_android/ven_prop_gondola_df.tga` | 294.9 КБ | Гондола (0.30 МБ). |
| `textures_android/ven_prop_boat_sail_alpha.tga` | 189.3 КБ | Парусная лодка (0.19 МБ; есть `boat_modern` 0.060 МБ). |
| `models/ven_landmark_zone_sm.pig` | 1.25 МБ | **Landmark-геометрия:** 77.8k v / 53.2k tris, 22 материала; есть LOD `ven_landmark_zone_sm_low*.pig` (0.14/0.10/0.03 МБ). |
| `models/ven_props_zone_sm.pig` | 735.6 КБ | Пропсы: 47.1k v / 31.9k tris, 12 материалов. |
| `models/ven_props_zone_06.pig` | 529.3 КБ | Пропсы зоны 06 (0.53 МБ; есть зоны 01–07, 0.22–0.53 МБ). |
| `models/ven_details_zone_03a.pig` | 448.9 КБ | Детали зоны 03a (0.45 МБ; есть 03b/03c). |
| `models/ven_bridgedetails_zone_04.pig` | 468.6 КБ | Детали моста зоны 04 (0.47 МБ). |
| `models/ven_terrain_zone_06b.pig` | 487.0 КБ | Террейн зоны 06b (0.49 МБ; 11 `ven_terrain_zone_*`, всего 2.88 МБ). |
| `models/ven_reflection.pig` | 480.4 КБ | Отражение (0.48 МБ; `ven_reflection_mesh.pig` 0.31 МБ). |
| `models/ven_islands.pig` | 112.2 КБ | Острова (0.11 МБ). |
| `models/ven_sea.pig` | 41.6 КБ | Море (0.042 МБ). |
| `models/ven_bridge_zone_04.pig` | 40.1 КБ | Мост зоны 04 (0.040 МБ). |

**Что вытащить:** Небо `ven_skybox`, атлас/геометрия `ven_landmark_zone_sm`, стены `ven_atlas_walls_01/02`, Сан-Марко, статуи, деревья, асфальт 01/02/04, гондола/парусник. Лучший биом для «вытащить готовый landmark-кусок» целиком.

### Legacy-Лондон (`ldn_*` и `lnd_*`): диффузы и landmark-атласы старого Лондона

В OBB остались два старых набора лондонских текстур. Именно они содержат **диффузные атласы** Big Ben, Tower Bridge, Buckingham Palace, London Eye, Westminster Abbey, Camden Lock, улиц и кирпичей; `ldn2_lm_*` — только лайтмапы. Моделей под эти landmark-текстуры почти нет: `ldn_*` — 9 PIG (74 КБ: скайбокс, фон Темзы, барьеры/стрелки, break-колонна), `lnd_*` — 3 PIG (50 КБ: телефонная будка, почтовый ящик, фонарь). Текстуры можно использовать как атласы на новой геометрии. Сводно: `ldn_*` — 70 base (61.31 МБ) + 28 alpha (23.45 МБ); `lnd_*` — 23 base (7.48 МБ) + 2 alpha (0.23 МБ).

**`ldn_*` (2013, текстуры неба/landmarks/улиц)**

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/ldn_skydome2.tga` | 5.26 МБ | **Небо:** 2048², 5.26 МБ; используется `models/ldn_skybox.pig`. |
| `textures_android/ldn_landmarks01_d.tga` | 3.48 МБ | Атлас лондонских landmarks (3.48 МБ). |
| `textures_android/ldn_atlas_props_df.tga` | 3.77 МБ | Атлас пропсов (3.77 МБ). |
| `textures_android/ldn_bigben_d.tga` | 855.5 КБ | Big Ben (0.86 МБ). |
| `textures_android/ldn_towerbridge_d.tga` | 804.6 КБ | Tower Bridge diffuse (0.81 МБ) + `ldn_towerbridge_a.tga` 0.21 МБ + alpha. |
| `textures_android/ldn_buckingham_palace_d.tga` | 824.0 КБ | Buckingham Palace diffuse (0.82 МБ) + `_a` 0.92 МБ + alpha. |
| `textures_android/ldn_londoneye_a.tga` | 1.02 МБ | London Eye (1.02 МБ; `ldn_londoneye_d.tga` 0.29 МБ) + alpha. |
| `textures_android/ldn_westminster_abbey_d.tga` | 827.0 КБ | Westminster Abbey (0.83 МБ). |
| `textures_android/ldn_camdenlock_front_d.tga` | 828.4 КБ | Camden Lock: фасад (0.83 МБ; `_bridge_d` 0.93 МБ, `_sidewall` 0.91 МБ) + alpha. |
| `textures_android/ldn_picadilly_d.tga` | 978.9 КБ | Piccadilly (0.98 МБ). |
| `textures_android/ldn_cityhall_d.tga` | 1.08 МБ | City Hall (1.08 МБ). |
| `textures_android/ldn_street01_d.tga` | 3.07 МБ | Улица 01 (3.07 МБ; есть `_red_d` 3.02 МБ) + alpha. |
| `textures_android/ldn_background_buildings_01_d.tga` | 832.6 КБ | Фоновые здания (0.83 МБ). |
| `textures_android/ldn_low_areas_1-5.tga` | 856.6 КБ | Low-LOD зоны 1–5 (0.86 МБ; есть 6–9, 10–13, 14–17, 18–20, 21–25). |
| `models/ldn_skybox.pig` | 4.11 КБ | Скайбокс: 0.004 МБ (материал → `ldn_skydome2.tga`). |
| `models/ldn_background_thames.pig` | 4.51 КБ | Фон Темзы (0.005 МБ). |
| `models/ldn_prop_break_pillar.pig` | 18.1 КБ | Разрушаемая колонна (0.018 МБ). |
| `models/ldn_normal_barriers.pig` | 9.83 КБ | Барьеры (0.010 МБ; `ldn_normal_arrows.pig` 0.006 МБ). |

**`lnd_*` (2014, магазины/пропсы/кирпич)**

| Файл в OBB | Размер | Что это / зачем |
| --- | ---: | --- |
| `textures_android/lnd_atlas_shops_df.tga` | 1.05 МБ | Атлас магазинов (1.05 МБ). |
| `textures_android/lnd_buildings_props_df.tga` | 938.3 КБ | Атлас зданий/пропсов (0.94 МБ). |
| `textures_android/lnd_tile_brickhoriz_df.tga` | 273.8 КБ | Кирпич горизонтальный (0.27 МБ; есть `brickbrown` 0.20 МБ, `brickwhite` 0.21 МБ). |
| `textures_android/lnd_tile_wallorange_df.tga` | 237.5 КБ | Стена оранжевая (0.24 МБ; есть `wallwhite` 0.18 МБ). |
| `textures_android/lnd_concrete_11_df.tga` | 187.3 КБ | Бетон 11 (0.19 МБ). |
| `textures_android/lnd_phonebox_df.tga` | 281.2 КБ | Телефонная будка (0.28 МБ; `_nm` 0.058 МБ). |
| `textures_android/lnd_mailbox_df.tga` | 285.6 КБ | Почтовый ящик (0.29 МБ; `_nm` 0.28 МБ). |
| `textures_android/lnd_streetlight_df.tga` | 212.2 КБ | Фонарь (0.21 МБ; `_nm` 0.058 МБ). |
| `textures_android/lnd_glass_dfa.tga` | 72.6 КБ | Стекло с alpha (0.073 МБ + alpha 0.23 МБ). |
| `models/lnd_prop_break_phonebox.pig` | 34.5 КБ | Телефонная будка: 0.035 МБ. |
| `models/lnd_prop_break_mailbox.pig` | 9.91 КБ | Почтовый ящик: 0.010 МБ. |
| `models/lnd_prop_break_streetlight.pig` | 5.83 КБ | Фонарь: 0.006 МБ. |

**Что вытащить:** `ldn_skydome2.tga`, `ldn_landmarks01_d.tga`, `ldn_bigben_d.tga`, `ldn_towerbridge_d/a`, `ldn_buckingham_palace_d/a`, `ldn_londoneye_a/d`, `ldn_westminster_abbey_d.tga`, `ldn_camdenlock_*`, `ldn_street01_d.tga`, `lnd_atlas_shops_df.tga`, `lnd_buildings_props_df.tga`, кирпичи и пропсы (будка/ящик/фонарь + их PIG). Для нового Лондона использовать вместе с `ldn2_area_*`/`ldn2_props_*`/`ldn2_trees_*` как геометрию и `ldn2_lm_*` как лайтмапы.

## Проверка парсинга и декодирования

`parse_pig` (импорт из `scripts/build_a8_cars.py`, только чтение OBB) успешно разобрал 22 выборочные модели; счётчики вершин/треугольников — по всем LOD-мешам объекта:

| PIG | Файл | Вершин | Треугольников | Материалов |
| --- | --- | ---: | ---: | ---: |
| `alp_area_10_props` | 254.2 КБ | 14 876 | 10 782 | 8 |
| `alp_prop_rockbig` | 12.4 КБ | 395 | 558 | 1 |
| `alp_panoramas` | 3.33 КБ | 119 | 192 | 1 |
| `bar_race_22_buildings_staticmesh` | 413.2 КБ | 30 283 | 16 763 | 12 |
| `bar_prop_lifeguardchair` | 15.1 КБ | 1 027 | 520 | 1 |
| `chn_landmark_bigstatue_a` | 73.9 КБ | 2 033 | 3 396 | 1 |
| `chn_area_11_villagea_props` | 472.4 КБ | 25 550 | 16 441 | 5 |
| `dub_area_03_levelshapes_lb` | 596.3 КБ | 32 620 | 18 854 | 19 |
| `guy_prop_spaceshuttle` | 78.7 КБ | 3 104 | 3 942 | 1 |
| `ice_town` | 280.9 КБ | 14 574 | 10 225 | 8 |
| `ice_zone06_harbour` | 375.5 КБ | 20 527 | 14 555 | 18 |
| `ldn2_props_25` | 429.7 КБ | 21 778 | 22 569 | 11 |
| `ldn2_background_01` | 254.8 КБ | 9 582 | 9 043 | 7 |
| `mon_area_05_buildings` | 404.3 КБ | 26 608 | 12 483 | 2 |
| `nev_smallbridge` | 316.3 КБ | 17 238 | 13 329 | 3 |
| `nev_openmine` | 362.8 КБ | 22 189 | 11 789 | 6 |
| `san_area_03_levelshapes` | 1.77 МБ | 26 604 | 18 114 | 20 |
| `san_prop_jet01` | 102.9 КБ | 5 460 | 5 528 | 1 |
| `tok_zone_22_props` | 913.9 КБ | 50 128 | 34 768 | 5 |
| `tok_tier3_building_tokyotower` | 13.3 КБ | 1 104 | 672 | 2 |
| `ven_landmark_zone_sm` | 1.25 МБ | 77 844 | 53 215 | 22 |
| `ven_props_zone_sm` | 735.6 КБ | 47 129 | 31 892 | 12 |

- **Ошибки парсера:** `models/chn_prop_dragon.pig` (73 473 Б), `models/chn_prop_dragon_c.pig` (73 756 Б), `models/dub_prop_chopper.pig` (49 931 Б) — `struct.error: unpack_from requires a buffer...` (парсер уходит за границу буфера). Нужна доработка под соответствующий вариант PIG; код в рамках инвентаризации не менялся.
- **Текстуры:** `decode_kty` успешно декодировал 16 ключевых текстур; контакт-лист `/tmp/opencode/a8_preview/_sheet.jpg` просмотрен: `alp_skybox` (2048²), `bar_skybox` (2048²), `chn_sky_01` (2048²), `dub_skybox4` (1024²), `tok_skybox` (2048²), `ven_skybox` (2048²) — валидные панорамные скайбоксы; `bar_prop_sagrada_df` (512²), `bar_prop_maremagnum_df` (1024²), `chn_prop_dragon_df` (512²), `dub_prop_jumeirahbigbuildings_df` (512²), `guy_prop_spaceshuttle_df` (1024²), `san_prop_battleship_01_df` (1024²), `tok_prop_mecha_df` (1024²), `ice_prop_church_df` (1024²), `nev_prop_mexicanhouses_df` (512²), `ven_lm_landmark_zone_sm` (2048²) — плотные атласы зданий/пропов. Дополнительно декодированы без сохранения в превью: `sky_iceland.tga` (1024²), `sky_nevada.tga` (1024²), `guy_skybox.tga` (1024²), `ldn_skydome2.tga` (2048²), `chn_atlas_asphalt_a_df.tga` (2048²).
- **`san_sky_01.tga`** — PVR3 1024×1024 (4 194 356 Б), не KTY11; `decode_kty` падает. Нужен отдельный путь: PVR3/raw RGBA-декодер (или использовать `san_atlas_panorama_01/02.tga` + `assets/online` HDRI).
- **Анимации/скины:** `parse_pig` читает узлы и меши, но скиннинг/анимации в `anims/` (128 файлов) и `*.pig` с анимационными узлами отдельно не проверялись; для статичных зданий, пропов и скал это не требуется.

## Рекомендации по извлечению и замене

1. **Демо-слой:** извлечь `skybox`/панорамы, landmark-атласы и 10–15 компактных PIG-моделей из шорт-листа, декодировать KTY→PNG/WebP, PIG→собственный формат/GLB. Использовать как demo-наполнение, не коммитить исходный OBB и не выдавать ассеты за свои.
2. **Публичный релиз:** заменить весь Gameloft-контент на CC0/CC-BY аналоги из `assets/online/` (Kenney, Poly Haven, 3dassets.dev с пометкой AI) или собственные процедурные модели; в `CREDITS.md` уже зафиксирован статус demo для машин/музыки/SFX — окружение из этого отчёта имеет тот же статус.
3. **Технически:** для массового извлечения нужен отдельный скрипт (например `build_a8_env.py`, не создавался): `zipfile` + `decode_kty` для текстур, `parse_pig` для мешей, конвертация ETC1→RGBA и LZ4-геометрии; для 3 проблемных PIG и PVR3 (`san_sky_01`) — отдельные ветки. 60–70% текстур — `lm_*`-лайтмапы, их не стоит тащить как diffuse; приоритет — `*_df`/`*_dfa` и `atlas_*`/`tile_*`.
4. **Проверка перед интеграцией:** у каждой текстуры проверять alpha-пару (`*.tga__alpha`), у моделей — число материалов (например, `ven_landmark_zone_sm.pig` — 22 материала, `san_area_03_levelshapes.pig` — 20, `dub_area_03_levelshapes_lb.pig` — 19): для веба их придётся батчить/атласить.

## Detail texture pack

Runtime-пак `web/public/assets/tex/detail.bin` (1 048 596 Б, magic `VTEX` v1, 4 слоя 256×256 RGBA8: нормали XY, roughness, albedo-детализация вокруг 0.5) собирается скриптом `scripts/build_detail_tex.py`. Все исходники тайловые; слои 2–3 процедурные (numpy, tileable) — в `assets/incoming/textures/` на момент сборки нужных текстур не было.

| Слой | Источник | Автор | Лицензия |
| --- | --- | --- | --- |
| 0 asphalt | [Asphalt 02](https://polyhaven.com/a/asphalt_02) (`asphalt_02_diff/nor_gl/rough_1k.jpg`) | Rob Tuytel | CC0 1.0, Poly Haven |
| 1 brick | [Brick Wall 04](https://polyhaven.com/a/brick_wall_04) (`brick_wall_04_diff/nor_gl/rough_1k.jpg`) | Dario Barresi, Dimitrios Savva, Rico Cilliers | CC0 1.0, Poly Haven |
| 2 soil | процедурный tileable fBm + галька (`make_soil`) | проект | — |
| 3 stone | процедурный tileable fBm + трещины (`make_stone`) | проект | — |
