# assets/incoming — open-licensed racing pack

Research + downloaded, legal, reusable content for virazh3d (Rust/WASM wgpu + TS). No game source was edited. Everything here is CC0 (textures, models) or ODbL 1.0 (track geometry, © OpenStreetMap contributors). No proprietary rips.

## Contents

| Path | What | Count / size | License |
| --- | --- | --- | --- |
| `tracks/*.json`, `tracks/rust/*.rs` | 5 arcade-scaled real circuits from OSM relations (2.85–3.10 km, 42–48 control points), QA metrics, Rust `Spec` snippets | 5 JSON, 5 snippets + `ALL_SPECS_SNIPPET.rs`, `preview.png` | ODbL 1.0 (© OpenStreetMap contributors) — `tracks/LICENSE.md` |
| `textures/<slug>/` | 10 CC0 PBR materials, 2K (2048×2048), 4 maps each (`diff`, `nor_gl`, `arm` or `ao`/`rough`); 9 Poly Haven + 1 ambientCG | 40 JPG, 123.6 MiB | CC0 1.0 — `textures/LICENSE.md` |
| `models/*.glb` | 6 environment GLBs from Kenney Racing Kit 2.0 (28–432 tris): grandstand, pit garage, banner tower, overhead lights, barrier, tree | 6 GLB, ~116 KiB | CC0 1.0 — `models/LICENSE.md` |
| `tools/` | `build_tracks.py` (OSM JSON → track JSON/Rust/QA/preview), `fetch_textures.py` (Poly Haven/ambientCG downloader) | 2 scripts | helper code |
| `_raw/` | Raw OSM relation extracts, Poly Haven/ambientCG API metadata, zips | ~38 MiB | mixed: ODbL (OSM), CC0 rest |

## Tracks at a glance

| Track | File | Length, m | N | minR, m | clearance*, m | mean dev, m |
| --- | --- | --- | --- | --- | --- | --- |
| Монца | `tracks/monza.json` | 2950 | 42 | 42.98 | 85.42 | 15.06 |
| Спа-Франкоршам | `tracks/spa.json` | 3100 | 44 | 12.54 | 56.61 | 43.65 |
| Интерлагос | `tracks/interlagos.json` | 2850 | 48 | 15.67 | 53.41 | 24.25 |
| Ред Булл Ринг | `tracks/red_bull_ring.json` | 2900 | 48 | 20.30 | 72.90 | 14.39 |
| Зандвоорт | `tracks/zandvoort.json` | 2900 | 46 | 15.73 | 40.42 | 21.42 |

\* Between centreline sections ≥100 m apart along the lap. All: 0 self-intersections on control polygon and smoothed path (simulated with the project's `build_path`). Details/method/Overpass errors: `tracks/README.md`.

Best 4 for arcade: **Монца, Ред Булл Ринг, Интерлагос, Спа-Франкоршам** (Зандвоорт — запасной; по метрикам ровнее Спа: minR 15.7 vs 12.5 m, клиренс 40 vs 57 m, отклонение 21 vs 44 m, но Спа — икона). Spa has the tightest radius and largest deviation from the scaled OSM centreline (heavy smoothing of Eau Rouge/Raidillon); widen `half` slightly or relax speed if needed.

Best textures for the renderer: `asphalt_track` (hero road), `asphalt_pit_lane`, `gravel`, `grass_lush` / `grass_ground`, `rock_face`, then trackside: `corrugated_iron_02`, `concrete_wall_008`, `brick_wall_006`, `roof_slates_02`.

## Integration notes

- Tracks: paste `tracks/rust/*_spec.rs` (or `ALL_SPECS_SNIPPET.rs`) inside `const SPECS` in `crates/sim/src/track.rs`. `MAP_COUNT` is currently 23 — bump by the number of tracks added (+5 for all) and add `Theme` presets for the `biome` hints. `hill`/`hill2` are suggested harmonics, not OSM elevation.
- Textures: masters are 2K. For 60 FPS/WASM, generate runtime 1K (environment 512) mips, keep 2K only on the road strip, use `arm` (AO/Roughness/Metalness packed) where present, compress to KTX2/Basis if the pipeline supports it. `assets/online/` already has 1K `asphalt_track`, `asphalt_02`, `brick_wall_04` from earlier.
- Models: low-poly (28–432 tris), flat-shaded Kenney style; good as prototypes/placeholders for stands, garages, lights, barriers, trees. No 1–5k-tri PBR environment models were found on Poly Haven; Kenney Racing Kit 2.0 is CC0.
- Attribution: add “© OpenStreetMap contributors” (ODbL) to the game credits/README for the track data; CC0 textures/models need no credit (optional: Poly Haven, ambientCG, Kenney).

## Verify / rebuild

```
python3 assets/incoming/tools/build_tracks.py      # offline, regenerates tracks/ from _raw/osm
python3 assets/incoming/tools/fetch_textures.py    # network, re-downloads 2K textures
```
