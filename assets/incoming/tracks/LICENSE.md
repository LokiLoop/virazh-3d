# Tracks — license and attribution (OpenStreetMap, ODbL 1.0)

Track centrelines in this directory are **derived data** from OpenStreetMap circuit relations:

> Track geometry © OpenStreetMap contributors, available under the Open Database License (ODbL) 1.0 — https://opendatacommons.org/licenses/odbl/1-0/ . OpenStreetMap copyright page: https://www.openstreetmap.org/copyright

## Source relations

| Local track | OSM relation | Name in OSM | Source page | Raw extract |
| --- | --- | --- | --- | --- |
| `monza.json` | [284565](https://www.openstreetmap.org/relation/284565) | Autodromo Nazionale Monza | https://www.openstreetmap.org/relation/284565 | `../_raw/osm/monza_relation.json` |
| `spa.json` | [284560](https://www.openstreetmap.org/relation/284560) | Circuit de Spa-Francorchamps | https://www.openstreetmap.org/relation/284560 | `../_raw/osm/spa_relation.json` |
| `interlagos.json` | [6781071](https://www.openstreetmap.org/relation/6781071) | Autódromo José Carlos Pace (Interlagos) | https://www.openstreetmap.org/relation/6781071 | `../_raw/osm/interlagos_relation.json` |
| `red_bull_ring.json` | [5309181](https://www.openstreetmap.org/relation/5309181) | Red Bull Ring | https://www.openstreetmap.org/relation/5309181 | `../_raw/osm/red_bull_ring_relation.json` |
| `zandvoort.json` | [13545573](https://www.openstreetmap.org/relation/13545573) | Circuit Zandvoort | https://www.openstreetmap.org/relation/13545573 | `../_raw/osm/zandvoort_relation.json` |

Each JSON's `source` block records the relation ID, OSM API URL, Overpass query, member way IDs, extract date and excluded ways. Extracts are OSM data and are themselves ODbL.

## What the ODbL requires from you

- **Attribution**: credit “© OpenStreetMap contributors” wherever the tracks are shipped or displayed (credits screen, README, map/UI). The Rust snippets keep this notice in comments.
- **Share-Alike**: if you distribute a modified database (JSON centrelines, Rust `SPECS` arrays, or any derived track database) publicly, it must stay under ODbL 1.0 (or a compatible license). Keeping the game code proprietary is fine; the derived track data must be offered under ODbL.
- **Keep notices**: do not remove `LICENSE.md`, the `source` block or attribution from redistributed copies.
- ODbL does not cover the OSM name/trademark; circuit names are used factually. This file is a practical notice, not legal advice.

## Scope of the ODbL data here

- Files: `*.json`, `rust/*.rs`, `preview.png` (visual derivative), `../_raw/osm/*_relation.json`.
- Software under `../tools/` is original helper code (not OSM data) and may be licensed separately; downloaded models/textures are CC0 (see `../models/LICENSE.md`, `../textures/LICENSE.md`).
