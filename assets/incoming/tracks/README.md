# Tracks — real circuits from OpenStreetMap (ODbL 1.0), arcade-scaled

5 closed circuits, 2.85–3.10 km, 42–48 brushed control points each, no self-intersections. Geometry verified by a Python port of `crates/sim/src/track.rs::build_path()` (centripetal Catmull-Rom → 512 resample → 128 smoothing passes → rescale to `length` → 2048 LUT). Game sources were not modified.

License/attribution: see `LICENSE.md` (© OpenStreetMap contributors, ODbL 1.0).

## Files

| Track | JSON | Rust snippet | length, m | source→arcade | ctrl pts | half, m | bank, ° | biome |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Монца (Италия) | `monza.json` | `rust/monza_spec.rs` | 2950 | 0.509 | 42 | 7.6 | 26 | `temperate_park` |
| Спа-Франкоршам (Бельгия) | `spa.json` | `rust/spa_spec.rs` | 3100 | 0.443 | 44 | 7.6 | 28 | `misty_forest` |
| Интерлагос (Бразилия) | `interlagos.json` | `rust/interlagos_spec.rs` | 2850 | 0.661 | 48 | 7.2 | 26 | `tropical_hills` |
| Ред Булл Ринг (Австрия) | `red_bull_ring.json` | `rust/red_bull_ring_spec.rs` | 2900 | 0.672 | 48 | 7.2 | 28 | `alpine_meadow` |
| Зандвоорт (Нидерланды) | `zandvoort.json` | `rust/zandvoort_spec.rs` | 2900 | 0.681 | 46 | 7.0 | 32 | `coastal_dunes` |

- `rust/ALL_SPECS_SNIPPET.rs` concatenates all five `Spec { ... },` entries.
- `preview.png` — gray = scaled OSM centreline, cyan = simulated smoothed path, orange = control points.
- Per-JSON: `control_points` (N unique [x,z] in metres), `contour_closed_m` (N+1, last = first), `length_m`, `half_width_m`, `bank_deg`, `country_ru`, `biome`, `environment_hint_ru`, `source`, `qa`, `hill`, `hill2`.

## QA (simulated with game `build_path`)

| Track | OSM relation | OSM centerline, m | Official length, m | N | selfX control/smoothed | min radius, m | min clearance, m* | margin over road width, m | mean dev from scaled OSM, m | Hausdorff, m |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| monza | [284565](https://www.openstreetmap.org/relation/284565) | 5794.1 | 5793 | 42 | 0 / 0 | 42.98 | 85.42 | 70.22 | 15.06 | 33.61 |
| spa | [284560](https://www.openstreetmap.org/relation/284560) | 6994.6 | 7004 | 44 | 0 / 0 | 12.54 | 56.61 | 41.41 | 43.65 | 112.66 |
| interlagos | [6781071](https://www.openstreetmap.org/relation/6781071) | 4308.2 | 4309 | 48 | 0 / 0 | 15.67 | 53.41 | 39.01 | 24.25 | 54.86 |
| red_bull_ring | [5309181](https://www.openstreetmap.org/relation/5309181) | 4300.1 | 4318 | 48 | 0 / 0 | 20.30 | 72.90 | 58.50 | 14.39 | 27.28 |
| zandvoort | [13545573](https://www.openstreetmap.org/relation/13545573) | 4253.2 | 4259 | 46 | 0 / 0 | 15.73 | 40.42 | 26.42 | 21.42 | 53.28 |

\* Minimum centreline distance between sections separated by ≥100 m along the lap (`qa.clearance_arc_separation_m`). All exceed road width (`2 × half`) plus ≥26 m. `selfX` counted on the control polygon and on the smoothed 2048-point LUT. Min radius is at the smoothed centreline; the tightest corners (Spa ≈12.5 m, Interlagos/Zandvoort ≈15.7 m) are the places to watch for AI and camera clipping — half-width is 7.0–7.6 m.

Coordinates: local tangent projection (WGS84 equirectangular at start/finish), metres; clockwise in x-right/z-up; control point 0 = start/finish at OSM start node; point 0→1 points +X; z bbox centred. `hill`/`hill2` are suggested elevation harmonics matching `Spec` fields, not OSM elevation data (not present in relation).

## Source extraction (Overpass / OSM API)

Query template (run for each relation ID):

```
[out:json][timeout:120];
rel(<ID>);
out body;
way(r);
out tags geom;
```

Raw responses: `../_raw/osm/<track>_relation.json` (extract date 2026-12-29). Per-track query, encoded GET URL, ordered member way IDs and excluded ways are in each JSON `source` block. Direct OSM API alternatives (no Overpass): `https://www.openstreetmap.org/api/0.6/relation/<ID>/full` (XML, already includes way geometry).

Member ways: `pit_lane` roles dropped automatically. Extra exclusions:
- Interlagos: way `33779109` ("Pit Lane").
- Red Bull Ring: ways `289111668` ("Boxenstraße" / pit lane), `823820476` ("MotoGP Long Lap Penalty"), `1077423714` ("Moto GP chicane") — without them the relation graph is not a single cycle.
- Monza, Spa, Zandvoort: no extras.

### Network log (2026-12-29)

Endpoint order tried: `https://overpass-api.de/api/interpreter`, `https://overpass.kumi.systems/api/interpreter`, `https://maps.mail.ru/osm/tools/overpass/api/interpreter`, `https://overpass.private.coffee/api/interpreter`.

- No `User-Agent` header → HTTP 406; `User-Agent: virazh3d-asset-research/1.0` required.
- `overpass-api.de` → HTTP 429 (server capacity) on some requests; later `curl: (35) TLS connect error ... unexpected eof` on connection.
- `overpass.kumi.systems` → HTTP 504.
- `overpass.private.coffee` → HTTP 504.
- Working fallback: `https://maps.mail.ru/osm/tools/overpass/api/interpreter` (used for Zandvoort; response saved as JSON). Other extracts were obtained from the main endpoint when it answered. If all mirrors fail, retry later, use POST, or use the direct OSM API URLs above.

Official F1 lengths are stored in `source.official_length_m`; OSM centreline lengths differ slightly (e.g. RBR 4300.1 vs 4318 — relation excludes some alternate/old sections).

## Excluded candidates

- **Suzuka** (relation 284570): real figure-8 with overpass; 2D centreline self-intersects (simulated selfX = 1, 2D clearance 1–3 m) → fails the no-self-intersection requirement.
- **Monaco** (relation 148194): OSM relation stale/broken (~24 m gaps near Casino, pit-exit branches), graph is not one clean cycle.

## Method (`../tools/build_tracks.py`, no network)

1. Read relation JSON, keep member ways except `pit_lane` role and exclusions, assert every vertex degree = 2, walk the single cycle starting at the start node.
2. Local tangent projection (WGS84 equirectangular at start), orient clockwise (x-right, z-up), rotate so start→next is +X, resample uniformly, pre-scale perimeter to target length.
3. Sample N = 42–48 points at equal arc length (index 0 = start/finish), rotate/scale again so the control polygon perimeter equals the declared length, centre z bbox, round to 1 cm.
4. Simulate game `build_path()` on the rounded control points, compute curvature radius, non-adjacent clearance (arc sep ≥100 m), self-intersections, deviation/Hausdorff vs scaled OSM, write JSON + Rust + preview.

Rebuild: `python3 assets/incoming/tools/build_tracks.py` (requires numpy, Pillow). Re-download raw OSM only if updating.

## Rust integration

Do **not** paste blindly as-is: `crates/sim/src/track.rs` currently has `const SPECS: [Spec; MAP_COUNT]` with `MAP_COUNT = 23`. For all 5 tracks bump to 28 and add matching `Theme` presets/fixtures for the new `biome` hints (`temperate_park`, `misty_forest`, `tropical_hills`, `alpine_meadow`, `coastal_dunes`), or paste fewer entries and bump accordingly. Snippets are `Spec { name, tagline, length, half, bank, hill, path, hill2 }` entries, ready to paste inside `const SPECS`.
