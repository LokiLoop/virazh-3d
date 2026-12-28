# Ассеты и лицензии

## Кестрел GT3 (Solstice)

Две модели базы «Кестрел» (`kestrel/gt3.vcar`, `kestrel/gt3s.vcar`) собраны скриптом `scripts/build_gt3.py` из GT3-кузова [solstice-racing](https://github.com/SamG-Coder/solstice-racing) (автор SamG-Coder, лицензия [MIT](https://github.com/SamG-Coder/solstice-racing/blob/main/LICENSE), Copyright 2026 SamG-Coder). Исходник — плоский GLB без текстур (`tools/blender/gt3r`, Blender + `make_lite.py`), ливреи получены перекраской материалов `paint`/`accent`/`caliper`, геометрия повёрнута на 180° по Y. В репозитории Solstice нет готовых бинарных моделей, текстур и карт: его графика процедурная, поэтому трассы, небо и пропы «Виража» тоже процедурные, но палитры и приёмы биомов подстроены под настроение Solstice. Текстура `kestrel/gt3.webp` — белая заглушка 1×1 (материалы GT3 чисто цветовые, без карт).

## Остальное

- Трассы (11 биомов), небо, город, пальмы, скалы, море, билборды, звук и интерфейс — процедурные, созданы для «ВИРАЖ 3D»; идеи и палитры вдохновлены Solstice (MIT).
- Название базы и машин «Кестрел» вымышлено; остальные машины — demo-ассеты Asphalt 8 (Gameloft, см. корневой `CREDITS.md`).
