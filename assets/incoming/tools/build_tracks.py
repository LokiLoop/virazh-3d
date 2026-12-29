#!/usr/bin/env python3
"""Build closed arcade-ready centreline JSON + Rust Spec snippets from raw OSM relation extracts.

Input : assets/incoming/_raw/osm/<id>_relation.json  (Overpass: rel(ID); out body; way(r); out tags geom;)
Output: assets/incoming/tracks/<id>.json, tracks/rust/<id>_spec.rs, tracks/rust/ALL_SPECS_SNIPPET.rs,
        tracks/preview.png

No network access here; raw OSM data is downloaded separately (see tracks/README.md).
Track data (c) OpenStreetMap contributors, ODbL 1.0.
"""
from __future__ import annotations

import json
import math
import urllib.parse
from collections import defaultdict
from datetime import date
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
RAW = ROOT / "_raw" / "osm"
OUT = ROOT / "tracks"
RUST = OUT / "rust"
R_EARTH = 6378137.0

# target_m: 2.2-3.1 km arcade length; n_ctrl: 24-48 control points; source_length_m: official lap length.
TRACKS = {
    "monza": {
        "name_ru": "Монца", "name_en": "Autodromo Nazionale Monza",
        "tagline": "Парк скорости: длинные прямые, шиканы и параболика",
        "country_ru": "Италия", "country_code": "IT", "city": "Монца",
        "biome": "temperate_park", "biome_ru": "Ломбардский парк",
        "environment_hint": "Вековые платаны и сосны, кирпичные виллы и паддок, красно-белые поребрики и барьеры; сухой солнечный день или золотой час.",
        "osm_relation": 284565, "start_node": 1828499259,
        "start_latlon": (45.6189632, 9.2811729),
        "exclude_ways": [], "target_m": 2950.0, "n_ctrl": 42,
        "source_length_m": 5793, "corners": 11,
        "half_width_m": 7.6, "bank_deg": 26.0,
        "hill": (1.6, 1.0 / 110.0, 0.4), "hill2": (0.45, 1.0 / 34.0, 1.3),
    },
    "spa": {
        "name_ru": "Спа-Франкоршам", "name_en": "Circuit de Spa-Francorchamps",
        "tagline": "Арденнский лес, Eau Rouge и мокрый асфальт",
        "country_ru": "Бельгия", "country_code": "BE", "city": "Спа",
        "biome": "misty_forest", "biome_ru": "Арденнский хвойный лес",
        "environment_hint": "Тёмные ели и туман, влажный асфальт, перепад высот Eau Rouge/Raidillon, красно-жёлтые поребрики; пасмурно или лёгкий дождь.",
        "osm_relation": 284560, "start_node": 258602622,
        "start_latlon": (50.4440643, 5.9651626),
        "exclude_ways": [], "target_m": 3100.0, "n_ctrl": 44,
        "source_length_m": 7004, "corners": 19,
        "half_width_m": 7.6, "bank_deg": 28.0,
        "hill": (6.0, 1.0 / 130.0, 0.8), "hill2": (1.3, 1.0 / 40.0, 2.1),
    },
    "interlagos": {
        "name_ru": "Интерлагос", "name_en": "Autódromo José Carlos Pace (Interlagos)",
        "tagline": "Волны Сан-Паулу: спуск, подъём и S do Senna",
        "country_ru": "Бразилия", "country_code": "BR", "city": "Сан-Паулу",
        "biome": "tropical_hills", "biome_ru": "Тропические холмы Сан-Паулу",
        "environment_hint": "Тропическая зелень и городские трибуны, красно-белые поребрики, жаркий день с облаками; подъём к стартовой прямой и спуск в S do Senna.",
        "osm_relation": 6781071, "start_node": 13826424125,
        "start_latlon": (-23.7037466, -46.6999799),
        "exclude_ways": [33779109], "target_m": 2850.0, "n_ctrl": 48,
        "source_length_m": 4309, "corners": 15,
        "half_width_m": 7.2, "bank_deg": 26.0,
        "hill": (4.6, 1.0 / 118.0, 1.7), "hill2": (1.1, 1.0 / 36.0, 0.6),
    },
    "red_bull_ring": {
        "name_ru": "Ред Булл Ринг", "name_en": "Red Bull Ring",
        "tagline": "Альпийские луга, быстрые дуги и крутые подъёмы",
        "country_ru": "Австрия", "country_code": "AT", "city": "Шпильберг",
        "biome": "alpine_meadow", "biome_ru": "Альпийские луга",
        "environment_hint": "Зелёные луга и ели, горы на горизонте, красно-белые трибуны Red Bull, солнечный день; выраженный перепад высот.",
        "osm_relation": 5309181, "start_node": 13826152421,
        "start_latlon": (47.2200148, 14.7651982),
        "exclude_ways": [289111668, 823820476, 1077423714], "target_m": 2900.0, "n_ctrl": 48,
        "source_length_m": 4318, "corners": 10,
        "half_width_m": 7.2, "bank_deg": 28.0,
        "hill": (5.4, 1.0 / 126.0, 2.2), "hill2": (1.2, 1.0 / 38.0, 1.0),
    },
    "zandvoort": {
        "name_ru": "Зандвоорт", "name_en": "Circuit Zandvoort",
        "tagline": "Дюны Северного моря, банковые виражи и ветер",
        "country_ru": "Нидерланды", "country_code": "NL", "city": "Зандвоорт",
        "biome": "coastal_dunes", "biome_ru": "Прибрежные дюны",
        "environment_hint": "Песчаные дюны и сухая трава, Северное море, банковые повороты, красно-бело-жёлтые барьеры; ветреная пасмурная погода.",
        "osm_relation": 13545573, "start_node": 12148116709,
        "start_latlon": (52.3894534, 4.5411848),
        "exclude_ways": [], "target_m": 2900.0, "n_ctrl": 46,
        "source_length_m": 4259, "corners": 14,
        "half_width_m": 7.0, "bank_deg": 32.0,
        "hill": (3.4, 1.0 / 108.0, 0.9), "hill2": (0.9, 1.0 / 33.0, 2.4),
    },
}

OVERPASS_QUERY = "[out:json][timeout:120];\nrel({rel});\nout body;\nway(r);\nout tags geom;"
OVERPASS_ENDPOINTS = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
    "https://maps.mail.ru/osm/tools/overpass/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
]


def haversine(a, b):
    lat1, lon1, lat2, lon2 = map(math.radians, [a[0], a[1], b[0], b[1]])
    h = math.sin((lat2 - lat1) / 2) ** 2 + math.cos(lat1) * math.cos(lat2) * math.sin((lon2 - lon1) / 2) ** 2
    return 2 * 6371000.0 * math.asin(math.sqrt(h))


def key(pt):
    return (round(pt["lat"], 7), round(pt["lon"], 7))


def assemble_cycle(cfg, tid):
    path = RAW / f"{tid}_relation.json"
    data = json.loads(path.read_text())
    rel = next(e for e in data["elements"] if e["type"] == "relation")
    assert rel["id"] == cfg["osm_relation"], (tid, rel["id"])
    ways = {e["id"]: e for e in data["elements"] if e["type"] == "way"}
    exclude = set(cfg["exclude_ways"])
    ids = [m["ref"] for m in rel["members"] if m["type"] == "way"
           and m.get("role") != "pit_lane" and m["ref"] in ways and m["ref"] not in exclude]
    edges, adj = {}, defaultdict(list)
    for wid in ids:
        g = ways[wid]["geometry"]
        a, b = key(g[0]), key(g[-1])
        edges[wid] = (a, b, g)
        adj[a].append(wid)
        adj[b].append(wid)
    for v, es in adj.items():
        if len(es) != 2:
            raise ValueError(f"{tid}: vertex {v} degree {len(es)}; relation graph is not a single cycle")
    # start from the member way that contains the start node, oriented toward it
    start_latlon = cfg["start_latlon"]

    def gdist(p):
        return haversine((p["lat"], p["lon"]), start_latlon)

    first_way = min(ids, key=lambda w: min(gdist(p) for p in ways[w]["geometry"]))
    a, b, g = edges[first_way]
    used, seq, pts = {first_way}, [first_way], []
    # orient first way so that travel passes closest to the start node
    gi = min(range(len(g)), key=lambda i: gdist(g[i]))
    if gi > len(g) - 1 - gi:
        g = list(reversed(g))
    pts.extend((p["lat"], p["lon"]) for p in g)
    cur = key(g[-1])
    while len(used) < len(ids):
        cand = [w for w in adj[cur] if w not in used]
        if len(cand) != 1:
            raise ValueError(f"{tid}: broken cycle at {cur}, candidates {cand}")
        w = cand[0]
        a, b, g = edges[w]
        if a == cur:
            pts.extend((p["lat"], p["lon"]) for p in g[1:])
            cur = b
        else:
            gg = list(reversed(g))
            pts.extend((p["lat"], p["lon"]) for p in gg[1:])
            cur = a
        used.add(w)
        seq.append(w)
    if key({"lat": pts[0][0], "lon": pts[0][1]}) != key({"lat": pts[-1][0], "lon": pts[-1][1]}):
        raise ValueError(f"{tid}: cycle does not close")
    pts = pts[:-1]
    start_idx = min(range(len(pts)), key=lambda i: haversine(pts[i], start_latlon))
    pts = pts[start_idx:] + pts[:start_idx]
    geo_len = sum(haversine(pts[i], pts[(i + 1) % len(pts)]) for i in range(len(pts)))
    return pts, seq, geo_len, rel, ways


def project_local(pts, origin):
    lat0, lon0 = map(math.radians, origin)
    out = []
    for lat, lon in pts:
        x = math.radians(lon - origin[1]) * R_EARTH * math.cos(lat0)
        z = math.radians(lat - origin[0]) * R_EARTH
        out.append((x, z))
    return np.asarray(out, dtype=float)


def signed_area(p):
    x, z = p[:, 0], p[:, 1]
    return 0.5 * float(np.sum(x * np.roll(z, -1) - np.roll(x, -1) * z))


def resample_closed(poly, n):
    q = np.vstack([poly, poly[:1]])
    seg = np.linalg.norm(np.diff(q, axis=0), axis=1)
    u = np.concatenate([[0.0], np.cumsum(seg)])
    target = np.arange(n) / n * u[-1]
    idx = np.clip(np.searchsorted(u, target, side="right") - 1, 0, len(seg) - 1)
    t = (target - u[idx]) / np.maximum(seg[idx], 1e-12)
    return q[idx] * (1 - t[:, None]) + q[idx + 1] * t[:, None]


def perimeter(poly):
    q = np.vstack([poly, poly[:1]])
    return float(np.sum(np.linalg.norm(np.diff(q, axis=0), axis=1)))


def rotate_to(pts, angle):
    c, s = math.cos(angle), math.sin(angle)
    return pts @ np.array([[c, -s], [s, c]]).T


def build_dense(cfg):
    tid = cfg["_tid"]
    pts, seq, geo_len, rel, ways = assemble_cycle(cfg, tid)
    plane = project_local(pts, cfg["start_latlon"])
    if signed_area(plane) > 0:  # normalize to clockwise in x-right / z-up, preserving point 0
        plane = np.vstack([plane[:1], plane[1:][::-1]])
    d = plane[1] - plane[0]
    plane = rotate_to(plane, -math.atan2(d[1], d[0]))
    dense = resample_closed(plane, 2048)
    dense *= (cfg["target_m"] / perimeter(dense))
    dense[:, 0] -= dense[0, 0]
    dense[:, 1] -= (dense[:, 1].min() + dense[:, 1].max()) / 2
    meta = {"geo_len": geo_len, "seq": seq, "rel": rel, "ways": ways, "osm_vertices": len(pts)}
    return dense, meta


# --- port of crates/sim/src/track.rs::build_path (CR + 512 resample + 128 smoothing passes + rescale) ---
def _cr_point(p0, p1, p2, p3, t):
    def knot(a, b):
        return max(math.hypot(a[0] - b[0], a[1] - b[1]), 1e-4) ** 0.5

    def mix(a, b, s):
        return (a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s)

    t0 = 0.0
    t1 = knot(p0, p1)
    t2 = t1 + knot(p1, p2)
    t3 = t2 + knot(p2, p3)
    tt = t1 + (t2 - t1) * t
    a1 = mix(p0, p1, (tt - t0) / (t1 - t0))
    a2 = mix(p1, p2, (tt - t1) / (t2 - t1))
    a3 = mix(p2, p3, (tt - t2) / (t3 - t2))
    b1 = mix(a1, a2, (tt - t0) / (t2 - t0))
    b2 = mix(a2, a3, (tt - t1) / (t3 - t1))
    return mix(b1, b2, (tt - t1) / (t2 - t1))


def game_build_path(ctrl, length):
    ctrl = np.asarray(ctrl, dtype=float)
    n = len(ctrl)
    raw = []
    for i in range(n):
        p0, p1, p2, p3 = ctrl[(i - 1) % n], ctrl[i], ctrl[(i + 1) % n], ctrl[(i + 2) % n]
        for k in range(32):
            raw.append(_cr_point(tuple(p0), tuple(p1), tuple(p2), tuple(p3), k / 32.0))
    pts = resample_closed(np.asarray(raw), 512)
    for _ in range(128):
        pts = 0.25 * np.roll(pts, 1, axis=0) + 0.5 * pts + 0.25 * np.roll(pts, -1, axis=0)
    scum = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(np.vstack([pts, pts[:1]]), axis=0), axis=1))])
    stotal = scum[-1]
    scale = length / stotal
    lut = []
    j = 0
    for k in range(2048):
        target = k / 2048.0 * stotal
        while j + 1 < 512 and scum[j + 1] < target:
            j += 1
        s0, s1 = scum[j], scum[j + 1]
        t = (target - s0) / (s1 - s0) if s1 > s0 else 0.0
        p = _cr_point(tuple(pts[(j - 1) % 512]), tuple(pts[j]), tuple(pts[(j + 1) % 512]), tuple(pts[(j + 2) % 512]), t)
        lut.append((p[0] * scale, p[1] * scale))
    lut = np.asarray(lut)
    prv, nxt = np.roll(lut, 1, axis=0), np.roll(lut, -1, axis=0)
    d = nxt - prv
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-12)
    ds = length / 2048.0
    dtx = np.roll(d[:, 0], -1) - np.roll(d[:, 0], 1)
    dtz = np.roll(d[:, 1], -1) - np.roll(d[:, 1], 1)
    curv = (dtx * (-d[:, 1]) + dtz * d[:, 0]) / (2.0 * ds)
    return lut, curv


def seg_intersections(poly):
    q = np.asarray(poly)
    n = len(q)

    def orient(a, b, c):
        return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])

    cnt = 0
    for i in range(n):
        a, b = q[i], q[(i + 1) % n]
        for j in range(i + 2, n):
            if i == 0 and j == n - 1:
                continue
            c, d = q[j], q[(j + 1) % n]
            if orient(a, b, c) * orient(a, b, d) < 0 and orient(c, d, a) * orient(c, d, b) < 0:
                cnt += 1
    return cnt


def point_to_poly_dist(points, poly):
    ab = np.roll(poly, -1, axis=0) - poly
    ab2 = np.maximum(np.sum(ab * ab, axis=1), 1e-12)
    out = []
    for p in points:
        ap = p - poly
        t = np.clip(np.sum(ap * ab, axis=1) / ab2, 0.0, 1.0)
        out.append(float(np.min(np.linalg.norm(poly + ab * t[:, None] - p, axis=1))))
    return np.asarray(out)


def clearance(lut, length, arc_exclude_m=100.0):
    """Min centreline distance between sections separated by >= arc_exclude_m along the lap."""
    p = lut[::4]
    m = len(p)
    ds = length / m
    arc = np.arange(m) * ds
    mind = 1e9
    for i in range(m):
        d = np.linalg.norm(p - p[i], axis=1)
        sep = np.abs(arc - arc[i])
        sep = np.minimum(sep, length - sep)
        d[sep < arc_exclude_m] = 1e9
        v = float(d.min())
        if v < mind:
            mind = v
    return mind


def fmt(x):
    return f"{x:.2f}"


def make_spec(cfg, ctrl):
    w = cfg["half_width_m"]
    rows = []
    chunk = 4
    for i in range(0, len(ctrl), chunk):
        rows.append("            " + ", ".join(f"({x:.2f}, {z:.2f})" for x, z in ctrl[i:i + chunk]) + ",")
    hill, hill2 = cfg["hill"], cfg["hill2"]
    return (
        f"    // {cfg['name_ru']} ({cfg['name_en']}); OSM relation {cfg['osm_relation']}; (c) OpenStreetMap contributors, ODbL 1.0.\n"
        f"    // Generated by assets/incoming/tools/build_tracks.py from tracks/{cfg['_tid']}.json. Paste inside `const SPECS`.\n"
        "    Spec {\n"
        f"        name: \"{cfg['name_ru']}\",\n"
        f"        tagline: \"{cfg['tagline']}\",\n"
        f"        length: {cfg['target_m']:.1f},\n"
        f"        half: {w:.1f},\n"
        f"        bank: {cfg['bank_deg']:.1f},\n"
        f"        hill: ({hill[0]:.1f}, 1.0 / {1/hill[1]:.0f}.0, {hill[2]:.1f}),\n"
        "        path: &[\n"
        + "\n".join(rows) + "\n"
        "        ],\n"
        f"        hill2: ({hill2[0]:.2f}, 1.0 / {1/hill2[1]:.0f}.0, {hill2[2]:.1f}),\n"
        "    },\n"
    )


def build_one(tid, cfg):
    cfg = dict(cfg, _tid=tid)
    dense, meta = build_dense(cfg)
    n = cfg["n_ctrl"]
    # N equal-arc-length control points (start/finish = index 0), then align point 0 -> point 1 with +X.
    idx = np.round(np.arange(n) / n * len(dense)).astype(int) % len(dense)
    idx[0] = 0
    ctrl = dense[idx].copy()
    d = ctrl[1] - ctrl[0]
    ctrl = rotate_to(ctrl, -math.atan2(d[1], d[0]))
    # Scale control polygon so its own perimeter matches the declared length, then center/align.
    ctrl *= cfg["target_m"] / perimeter(ctrl)
    ctrl[:, 0] -= ctrl[0, 0]
    ctrl[:, 1] -= (ctrl[:, 1].min() + ctrl[:, 1].max()) / 2
    ctrl_r = np.round(ctrl, 2)
    # rounding can leave start x != 0 exactly; keep as rounded
    ctrl_list = [[float(fmt(x)), float(fmt(z))] for x, z in ctrl_r]
    ctrl = np.asarray(ctrl_list)
    ctrl_per = perimeter(ctrl)
    control_selfx = seg_intersections(ctrl)

    lut, curv = game_build_path(ctrl, cfg["target_m"])
    k = np.abs(curv)
    min_r = float(1.0 / k.max())
    p95_r = float(1.0 / np.percentile(k, 95))
    lut_selfx = seg_intersections(lut[::4])
    clr = clearance(lut, cfg["target_m"])
    # fidelity against the uniformly scaled OSM centreline (both compared on 512-point resampling)
    src_s = resample_closed(dense, 512)
    sim_s = resample_closed(lut, 512)
    d_src2sim = point_to_poly_dist(src_s, sim_s)
    d_sim2src = point_to_poly_dist(sim_s, src_s)
    mean_dev = float(d_src2sim.mean())
    haus = float(max(d_src2sim.max(), d_sim2src.max()))
    spac = np.linalg.norm(np.diff(np.vstack([ctrl, ctrl[:1]]), axis=0), axis=1)
    lengths = np.linalg.norm(np.diff(np.vstack([lut, lut[:1]]), axis=0), axis=1)

    q = OVERPASS_QUERY.format(rel=cfg["osm_relation"])
    overpass_url = OVERPASS_ENDPOINTS[0] + "?data=" + urllib.parse.quote(q, safe="")
    rel = meta["rel"]
    source = {
        "name": "OpenStreetMap",
        "dataset": cfg["name_en"],
        "copyright": "© OpenStreetMap contributors",
        "license": "ODbL 1.0 (Open Database License)",
        "license_url": "https://opendatacommons.org/licenses/odbl/1-0/",
        "attribution": "© OpenStreetMap contributors",
        "osm_relation_id": cfg["osm_relation"],
        "osm_relation_url": f"https://www.openstreetmap.org/relation/{cfg['osm_relation']}",
        "osm_full_xml_url": f"https://www.openstreetmap.org/api/0.6/relation/{cfg['osm_relation']}/full",
        "osm_way_ids_ordered": meta["seq"],
        "overpass_query": q,
        "overpass_api_url": overpass_url,
        "overpass_mirrors": OVERPASS_ENDPOINTS[1:],
        "raw_extract": f"_raw/osm/{tid}_relation.json",
        "extract_date": "2026-12-29",
        "official_length_m": cfg["source_length_m"],
        "osm_centerline_length_m": round(meta["geo_len"], 1),
        "osm_vertices": meta["osm_vertices"],
        "excluded_ways": cfg["exclude_ways"],
        "method": "OSM relation type=circuit member ways (pit_lane excluded) -> WGS84 local tangent projection -> clockwise orientation, start/finish at OSM start node -> uniform equi-arc-length sampling in local metres -> scaled to length_m -> rounded to 1 cm -> validated against ported build_path().",
    }
    document = {
        "schema": "virazh3d.incoming.track.v1",
        "id": tid,
        "name_ru": cfg["name_ru"],
        "name_en": cfg["name_en"],
        "tagline_ru": cfg["tagline"],
        "country_ru": cfg["country_ru"],
        "country_code": cfg["country_code"],
        "city": cfg["city"],
        "biome": cfg["biome"],
        "biome_ru": cfg["biome_ru"],
        "environment_hint_ru": cfg["environment_hint"],
        "length_m": cfg["target_m"],
        "half_width_m": cfg["half_width_m"],
        "road_width_m": round(cfg["half_width_m"] * 2, 1),
        "bank_deg": cfg["bank_deg"],
        "corners": cfg["corners"],
        "scale_source_to_arcade": round(cfg["target_m"] / cfg["source_length_m"], 4),
        "units": "metres; x = right/east-ish after rotation, z = up/north-ish after rotation",
        "projection": {
            "type": "local tangent plane (WGS84 equirectangular at origin)",
            "origin_lat": cfg["start_latlon"][0],
            "origin_lon": cfg["start_latlon"][1],
            "start_node_id": cfg["start_node"],
            "start_lat": cfg["start_latlon"][0],
            "start_lon": cfg["start_latlon"][1],
            "note": "Origin corresponds to track point 0 (start/finish). Control points are rotated so point 0 -> point 1 points +X; loop is clockwise in x-right / z-up.",
        },
        "closed": True,
        "orientation": "clockwise (x-right, z-up)",
        "control_points_count": len(ctrl_list),
        "control_points": ctrl_list,
        "contour_closed_m": ctrl_list + [ctrl_list[0]],
        "control_polyline_length_m": round(ctrl_per, 2),
        "qa": {
            "self_intersections_control_polygon": control_selfx,
            "simulated_with_game_build_path": True,
            "simulated_path_length_m": cfg["target_m"],
            "self_intersections_smoothed_centerline": lut_selfx,
            "min_radius_m": round(min_r, 2),
            "p95_radius_m": round(p95_r, 2),
            "min_nonadjacent_clearance_m": round(clr, 2),
            "clearance_arc_separation_m": 100.0,
            "road_width_clearance_margin_m": round(clr - cfg["half_width_m"] * 2, 2),
            "mean_deviation_from_scaled_osm_m": round(mean_dev, 2),
            "hausdorff_from_scaled_osm_m": round(haus, 2),
            "min_control_spacing_m": round(float(spac.min()), 2),
            "max_control_spacing_m": round(float(spac.max()), 2),
        },
        "source": source,
        "rust_spec_file": f"rust/{tid}_spec.rs",
        "game_theme_hint": cfg["biome"],
        "hill": {"amp": cfg["hill"][0], "wavelength_m": round(1 / cfg["hill"][1], 2), "phase": cfg["hill"][2]},
        "hill2": {"amp": cfg["hill2"][0], "wavelength_m": round(1 / cfg["hill2"][1], 2), "phase": cfg["hill2"][2]},
    }
    (OUT / f"{tid}.json").write_text(json.dumps(document, indent=2, ensure_ascii=False) + "\n")
    (RUST / f"{tid}_spec.rs").write_text(make_spec(cfg, ctrl_list))
    print(f"{tid:13} N={len(ctrl_list):2} ctrlPer={ctrl_per:7.2f} selfX={control_selfx}/{lut_selfx} "
          f"minR={min_r:5.1f} clr={clr:5.1f} meanDev={mean_dev:4.1f} haus={haus:5.1f} srcLen={meta['geo_len']/1000:.3f}km")
    return dense, lut, ctrl_list, document


def preview(rows):
    cell_w, cell_h = 480, 430
    cols = 2
    n = len(rows)
    sheet = Image.new("RGB", (cell_w * cols, cell_h * ((n + 1) // 2)), (13, 16, 22))
    dr = ImageDraw.Draw(sheet)
    for k, (tid, dense, lut, ctrl, doc) in enumerate(rows):
        ox = (k % cols) * cell_w + cell_w / 2
        oy = (k // cols) * cell_h + cell_h / 2 + 10
        allp = np.vstack([dense, lut])
        ext = max(np.ptp(allp[:, 0]), np.ptp(allp[:, 1]))
        sc = min(cell_w, cell_h - 40) * 0.80 / ext
        cx = (allp[:, 0].min() + allp[:, 0].max()) / 2
        cy = (allp[:, 1].min() + allp[:, 1].max()) / 2

        def tr(p):
            return [(ox + (x - cx) * sc, oy - (y - cy) * sc) for x, y in p]

        dr.line(tr(np.vstack([dense, dense[:1]])), fill=(105, 110, 122), width=2)
        dr.line(tr(np.vstack([lut, lut[:1]])), fill=(72, 214, 255), width=3)
        for x, y in ctrl:
            px, py = ox + (x - cx) * sc, oy - (y - cy) * sc
            dr.ellipse((px - 3, py - 3, px + 3, py + 3), fill=(255, 188, 64))
        dr.text((ox - cell_w / 2 + 10, oy - cell_h / 2 + 2),
                f"{doc['name_en']} | {doc['length_m']:.0f} m | {doc['control_points_count']} pts", fill=(238, 240, 245))
        qa = doc["qa"]
        dr.text((ox - cell_w / 2 + 10, oy - cell_h / 2 + 16),
                f"cyan = build_path() sim, gray = scaled OSM, dots = control | minR {qa['min_radius_m']} m, clr {qa['min_nonadjacent_clearance_m']} m",
                fill=(160, 168, 182))
    sheet.save(OUT / "preview.png")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    RUST.mkdir(parents=True, exist_ok=True)
    rows, all_specs = [], []
    for tid, cfg in TRACKS.items():
        dense, lut, ctrl, doc = build_one(tid, cfg)
        rows.append((tid, dense, lut, ctrl, doc))
        all_specs.append(make_spec(dict(cfg, _tid=tid), ctrl))
    header = (
        "// virazh3d — 5 arcade-adapted real circuits (snippet only; source files untouched).\n"
        "// Track geometry © OpenStreetMap contributors, ODbL 1.0. See assets/incoming/tracks/LICENSE.md.\n"
        "// Paste entries inside `const SPECS: [Spec; MAP_COUNT]` in crates/sim/src/track.rs\n"
        "// and bump MAP_COUNT / add Theme presets separately.\n\n"
    )
    (RUST / "ALL_SPECS_SNIPPET.rs").write_text(header + "\n".join(all_specs))
    preview(rows)
    print("wrote", len(rows), "tracks at", OUT)


if __name__ == "__main__":
    main()
