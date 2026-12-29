# Textures — licenses and provenance

10 PBR materials, 40 JPG maps, 2048×2048 (2K), total 123.6 MiB. All **CC0 1.0 Universal (Public Domain Dedication)** — https://creativecommons.org/publicdomain/zero/1.0/ . No attribution required; credits below are optional.

- Downloaded: 2026-12-29 via `tools/fetch_textures.py` (machine-readable manifest: `manifest.json`).
- Raw API metadata: `_raw/polyhaven_*_files.json`, `_raw/ambientcg_Grass005.json`; archives `_raw/Grass005_2K-JPG.zip`.
- AI-generated: no. Poly Haven materials are authored/photogrammetry sources (metadata has no AI flag); ambientCG Grass005 metadata `creationMethod: PBRProcedural`.
- Original files are kept unmodified; local names are `<asset>_<map>_2k.jpg`.
- Color space: `diff` = sRGB albedo; `nor_gl` = OpenGL tangent-space normal (+Y up, for wgpu); `arm` = AO (R) / Roughness (G) / Metalness (B); `rough` = grayscale roughness; `ao` = grayscale ambient occlusion.
- Poly Haven has both `arm` and `rough`: use `arm` when a single packed texture is preferred, `rough` if separate maps are expected. ambientCG set has no separate metalness (grass = dielectric) and no ARM pack.

| Directory | Title | Author(s) | Source | License | Page | Maps |
| --- | --- | --- | --- | --- | --- | --- |
| `asphalt_track/` | Asphalt Track | Dimitrios Savva | Poly Haven | CC0 1.0 | https://polyhaven.com/a/asphalt_track | diff, nor_gl, arm, rough |
| `asphalt_pit_lane/` | Asphalt Pit Lane | Dimitrios Savva | Poly Haven | CC0 1.0 | https://polyhaven.com/a/asphalt_pit_lane | diff, nor_gl, arm, rough |
| `brick_wall_006/` | Brick Wall 006 | Jan Burghardt | Poly Haven | CC0 1.0 | https://polyhaven.com/a/brick_wall_006 | diff, nor_gl, arm, rough |
| `concrete_wall_008/` | Concrete Wall 008 | Dario Barresi, Charlotte Baglioni | Poly Haven | CC0 1.0 | https://polyhaven.com/a/concrete_wall_008 | diff, nor_gl, arm, rough |
| `gravel/` | Gravel | Dimitrios Savva | Poly Haven | CC0 1.0 | https://polyhaven.com/a/gravel | diff, nor_gl, arm, rough |
| `grass_ground/` | Grass Ground | Charlotte Baglioni | Poly Haven | CC0 1.0 | https://polyhaven.com/a/grass_ground | diff, nor_gl, arm, rough |
| `rock_face/` | Rock Face | Greg Zaal, Dario Barresi | Poly Haven | CC0 1.0 | https://polyhaven.com/a/rock_face | diff, nor_gl, arm, rough |
| `corrugated_iron_02/` | Corrugated Iron 02 | Jenelle van Heerden, Sergej Majboroda | Poly Haven | CC0 1.0 | https://polyhaven.com/a/corrugated_iron_02 | diff, nor_gl, arm, rough |
| `roof_slates_02/` | Roof Slates 02 | Rob Tuytel | Poly Haven | CC0 1.0 | https://polyhaven.com/a/roof_slates_02 | diff, nor_gl, arm, rough |
| `grass_lush/` | Grass 005 | ambientCG (Lennart Demes) | ambientCG | CC0 1.0 | https://ambientcg.com/view?id=Grass005 | diff, nor_gl, rough, ao |

Notes:
- `asphalt_track` and `asphalt_pit_lane` are the primary road surfaces; `gravel` is the runoff/trap; `grass_ground` (dry meadow) and `grass_lush` (dense lawn) cover infield/dunes; `rock_face` for cliffs/hills; `brick_wall_006`, `concrete_wall_008`, `corrugated_iron_02`, `roof_slates_02` for walls, pit buildings, grandstands and roofs.
- Filenames: Poly Haven `<asset>_{diff,nor_gl,arm,rough}_2k.jpg`; ambientCG `Grass005_{diff,nor_gl,rough,ao}_2k.jpg`.
- Total size 123.6 MiB at 2K. For runtime FPS use downsampled 1K/512 derivatives, pack AO/roughness/metalness into one ARM texture, and compress with KTX2/Basis; keep 2K only for the road strip.
- ambientCG zip also contains NormalDX/Displacement/Blender/USDC extras not extracted; only the four maps above were copied.
