#!/usr/bin/env python3
"""Builds .vcar + per-car color atlas from prepped real car geometry.

Input:  assets/cars-src-sc/<slug>.glb (source materials/textures)
        assets/cars-prep/<slug>.npz (geometry from scripts/blender/prep_real_car.py)
Output: web/public/assets/cars/<base>/<id>.vcar + <id>.webp + manifest.json

Usage: python3 scripts/build_real_cars.py [slug ...]
"""
import io
import json
import math
import os
import re
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_cars import OUT, PARTS, ROOT, build_vcar, clamp01, image_bytes, parse_glb, pack_flags

SRC = os.path.join(ROOT, "assets", "cars-src-sc")
PREP = os.path.join(ROOT, "assets", "cars-prep")
ATLAS = 1024
TILE = 256
GRID = 4
MAX_TILES = 16
# Cars whose wheel UVs collapse onto a flat colour swatch (artura): force dark metallic rims instead of white.
WHEEL_OVERRIDE = {"artura": {"gi": 16, "metal": 0.85, "rough": 0.38, "tint": (0.50, 0.50, 0.52)}}
WHEELS = ("wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr")
# stock paint override (linear rgb) for chosen liveries
STOCK_PAINT = {"f488": (0.50, 0.015, 0.015), "nine11": (0.42, 0.44, 0.47)}
# duplicate shell materials that z-fight with the paint layer (coincident geometry -> "camo" shimmer)
DROP_GI = {"nine11": {0}}

# key -> (slug, base, id, display name, blurb)
CARS = [
    (24, "artura", "kestrel", "artura", "McLaren Artura",
     "Гибридный суперкар из Уокинга: 3.0 V6 twin-turbo и лёгкое карбоновое шасси."),
    (25, "570s", "kestrel", "570s", "McLaren 570S",
     "Среднемоторный спорткар с 3.8 V8 twin-turbo и карбоновой монококом."),
    (26, "f40", "lemans", "f40", "Ferrari F40",
     "Последний проект Энцо Феррари: твин-турбо V8, карбон и 324 км/ч."),
    (27, "f488", "lemans", "f488", "Ferrari 488 Pista Spider",
     "Маранелло, 3.9 V8 twin-turbo: 720 сил, открытый кузов и молниеносный отклик."),
    (28, "f812", "lemans", "f812", "Ferrari 812 Superfast",
     "Атмосферный V12 6.5 на 800 сил — фронтальная классика в гиперкаровом темпе."),
    (29, "roma", "lemans", "roma", "Ferrari Roma",
     "Итальянский гран-туризмо: элегантный силуэт и 620-сильный V8."),
    (30, "elva", "lemans", "elva", "McLaren Elva",
     "Открытый баркетта без крыши и стекла: только ветер, карбон и 815 сил."),
    (31, "f1lm", "lemans", "f1lm", "McLaren F1 LM",
     "Легендарный трековый F1: оранжевый, лёгкий и созданный для Ле-Мана."),
    (32, "revuelto", "hyper", "revuelto", "Lamborghini Revuelto",
     "Новый флагман Сант-Агаты: V12 плюс три электромотора."),
    (33, "temerario", "hyper", "temerario", "Lamborghini Temerario",
     "Наследник Huracan: 4.0 V8 twin-turbo и 10 000 оборотов."),
    (34, "sf90", "hyper", "sf90", "Ferrari SF90 XX Stradale",
     "Первый гибридный гиперкар Ferrari: 1000 сил, четыре ведущих колеса."),
    (35, "aventador", "hyper", "aventador", "Lamborghini Aventador",
     "Клинки, двери-ножницы и атмосферный V12 6.5."),
    (36, "lanzador", "hyper", "lanzador", "Lamborghini Lanzador",
     "Первый электрический гран-туризмо Lamborghini: 2+2 и 1000+ сил."),
    (37, "nine11", "streets", "911", "Porsche 911 Carrera 4S",
     "Эталон управляемости из Цуффенхаузена: оппозитный мотор сзади и лёгкость в каждом повороте."),
    (38, "m4", "streets", "m4", "BMW M4 Competition",
     "3.0 twin-turbo inline-six, широкие арки и характер M-серии."),
    (39, "huracan", "streets", "huracan", "Lamborghini Huracán EVO",
     "V10 5.2, полный привод и хищный силуэт EVO."),
    (40, "m3", "streets", "m3", "BMW M3",
     "Седан-легенда с рядной шестёркой twin-turbo и агрессивной решёткой G80."),
    (41, "gallardo", "streets", "gallardo", "Lamborghini Gallardo",
     "Первый массовый V10 Lamborghini — компактный, точный и злой."),
    (42, "urus", "streets", "urus", "Lamborghini Urus",
     "Первый супер-SUV с бычьим характером: 4.0 V8 twin-turbo и скорость везде."),
    (43, "m2", "streets", "m2", "BMW M2",
     "Компактная заряженная двойка: шестицилиндр и управляемость карта."),
]

BASE_META = {
    "kestrel": {"name": "McLaren", "tagline": "Artura · 570S · Solstice GT", "accent": "#ff8a3d"},
}

WHEEL_SUB = ("wheel", "tire", "tyre", "pneu", "felge", "jante", "cerchio", "neumatic", "llanta", "rubber", "hubcap")
NOWHEEL_SUB = ("caliper", "calliper", "brake", "disc", "disk", "suspension", "liner", "arch")
GLASS_TERMS = ("glass", "window", "windshield", "windscreen", "vetro", "vidro", "lunette", "parabrisas")
INTERIOR_TERMS = ("interior", "cockpit", "cabin", "upholster", "headliner", "seat", "dashboard", "dashbard", "steering", "instrum", "carpet")
GENERIC_NAME = re.compile(r"^(mat[_-]?\d+(?:[_-]\d+)*|material(?:[._]\d+)?|default.*|none)$")


def norm_tokens(s):
    return re.findall(r"[a-z]+", s.lower())


def wheel_keyword(s):
    for t in norm_tokens(s):
        if any(k in t for k in WHEEL_SUB):
            return True
        if t in ("rim", "rims") or t.endswith("rims") or (t.endswith("rim") and t not in ("trim", "prim")):
            return True
    return False


def red_like(base, nm):
    r, g, b = base[0], base[1], base[2]
    if r > 1.8 * max(g, b, 0.02) and r > 0.12:
        return True
    toks = set(norm_tokens(nm))
    return "red" in toks and ("glass" in toks or "light" in toks)


def mat_nodes_map(j):
    nodes = j.get("nodes", [])
    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    out = [set() for _ in j.get("materials", [])]
    for i, n in enumerate(nodes):
        if "mesh" not in n:
            continue
        names = []
        cur, depth = i, 3
        while cur is not None and depth > 0:
            names.append(nodes[cur].get("name", ""))
            cur = parent.get(cur)
            depth -= 1
        ch = " ".join(names)
        for pr in j["meshes"][n["mesh"]].get("primitives", []):
            if "material" in pr:
                out[pr["material"]].add(ch)
    return out


def material_class(m, full):
    nm = m.get("name", "").lower()
    if any(k in full.lower() for k in INTERIOR_TERMS):
        return "drop"
    if any(k in nm for k in NOWHEEL_SUB):
        return "nospin"
    if wheel_keyword(full) and "trim" not in nm and "carpaint" not in nm:
        return "wheel"
    pbr = m.get("pbrMetallicRoughness", {})
    ext = m.get("extensions", {})
    tr = ext.get("KHR_materials_transmission", {}).get("transmissionFactor", 0.0)
    alpha = m.get("alphaMode", "OPAQUE")
    base = pbr.get("baseColorFactor", [1, 1, 1, 1])
    red = red_like(base, nm)
    neutral = max(base[:3]) - min(base[:3]) < 0.18
    toks = set(norm_tokens(full))
    glass_term = any(k in toks for k in GLASS_TERMS) or any(k in nm for k in GLASS_TERMS)
    if not red:
        if tr > 0.2:
            return "glass"
        if glass_term and alpha in ("BLEND", "MASK") and neutral:
            return "glass"
    return "body"


def srgb_to_lin(arr):
    return np.where(arr <= 0.04045, arr / 12.92, ((arr + 0.055) / 1.055) ** 2.4)


class TexCache:
    def __init__(self, j, blob):
        self.j = j
        self.blob = blob
        self.rgb = {}
        self.mean = {}
        self.mr = {}

    def image(self, img_idx):
        if img_idx not in self.rgb:
            im = Image.open(io.BytesIO(image_bytes(self.j, self.blob, img_idx))).convert("RGB")
            self.rgb[img_idx] = im
        return self.rgb[img_idx]

    def tex_image(self, tex_ref):
        if tex_ref is None:
            return None
        t = self.j["textures"][tex_ref["index"]]
        return t.get("source")

    def mean_color(self, img_idx, mime_is_srgb=True):
        key = (img_idx, mime_is_srgb)
        if key not in self.mean:
            im = self.image(img_idx).resize((64, 64), Image.Resampling.BILINEAR)
            arr = np.asarray(im, dtype=np.float32) / 255.0
            if mime_is_srgb:
                arr = srgb_to_lin(arr)
            self.mean[key] = arr.reshape(-1, 3).mean(axis=0)
        return self.mean[key]

    def mean_mr(self, img_idx):
        if img_idx not in self.mr:
            im = self.image(img_idx).resize((64, 64), Image.Resampling.BILINEAR)
            arr = np.asarray(im, dtype=np.float32) / 255.0
            self.mr[img_idx] = (float(arr[..., 1].mean()), float(arr[..., 2].mean()))
        return self.mr[img_idx]


def apply_tt(uv, tt):
    if not tt:
        return uv
    sx, sy = tt.get("scale", [1.0, 1.0])
    rot = tt.get("rotation", 0.0)
    tx, ty = tt.get("offset", [0.0, 0.0])
    c, s = math.cos(rot), math.sin(rot)
    u = uv[:, 0] * sx
    v = uv[:, 1] * sy
    out = np.empty_like(uv)
    out[:, 0] = c * u - s * v + tx
    out[:, 1] = s * u + c * v + ty
    return out


def build_car(key, slug, base, car_id, car_name, blurb, manifest, credits):
    glb = os.path.join(SRC, slug + ".glb")
    npz = os.path.join(PREP, slug + ".npz")
    if not os.path.exists(npz):
        print(f"SKIP {slug}: no {npz}")
        return False
    j, blob = parse_glb(glb)
    d = np.load(npz)
    gmats = j.get("materials", [])
    slot_g = d["gmat_slots"]
    mat_nodes = mat_nodes_map(j)
    names = [m.get("name", "") for m in gmats]
    fulls = []
    for i in range(len(gmats)):
        nm = names[i].lower()
        if GENERIC_NAME.match(nm):
            fulls.append(names[i] + " " + " ".join(sorted(mat_nodes[i])))
        else:
            fulls.append(names[i])
    classes = [material_class(gmats[i], fulls[i]) for i in range(len(gmats))]

    parts_np = []
    area_by_g = np.zeros(len(gmats), dtype=np.float64)
    total_tris = 0
    for k in range(6):
        pos = d[f"p{k}_pos"].astype(np.float32)
        nrm = d[f"p{k}_nrm"].astype(np.float32)
        uv = d[f"p{k}_uv"].astype(np.float32)
        mat = d[f"p{k}_mat"].astype(np.int32)
        idx = d[f"p{k}_idx"].astype(np.int32)
        area = d[f"p{k}_area"].astype(np.float32)
        parts_np.append((pos, nrm, uv, mat, idx, area))
        total_tris += len(idx) // 3
        if k != 1 and len(idx):
            tri_m = mat[idx].reshape(-1, 3)[:, 0]
            gtri = np.where((tri_m >= 0) & (tri_m < len(slot_g)), slot_g[np.clip(tri_m, 0, len(slot_g) - 1)], -1)
            for gi in np.unique(gtri):
                if gi >= 0:
                    area_by_g[gi] += float(area[gtri == gi].sum())

    tc = TexCache(j, blob)
    # textured baseColor materials ranked by surface area
    textured = []
    for gi, m in enumerate(gmats):
        if classes[gi] in ("drop", "glass"):
            continue
        pbr = m.get("pbrMetallicRoughness", {})
        tref = pbr.get("baseColorTexture")
        img = tc.tex_image(tref)
        if tref is not None and img is not None:
            textured.append((gi, img, area_by_g[gi] if gi < len(area_by_g) else 0.0))
    textured.sort(key=lambda t: -t[2])
    tiled = {gi: (tile_i, img) for tile_i, (gi, img, _) in enumerate(textured[:MAX_TILES])}
    tiled_clamp = {}
    for gi, m in enumerate(gmats):
        if gi not in tiled:
            continue
        tref = m.get("pbrMetallicRoughness", {}).get("baseColorTexture") or {}
        tidx = tref.get("index")
        wrap_s = wrap_t = 10497
        if tidx is not None:
            tdef = j.get("textures", [])[tidx]
            sidx = tdef.get("sampler")
            if sidx is not None and sidx < len(j.get("samplers", [])):
                smp = j["samplers"][sidx]
                wrap_s = smp.get("wrapS", 10497)
                wrap_t = smp.get("wrapT", 10497)
        tiled_clamp[gi] = (wrap_s != 10497, wrap_t != 10497)
    if len(tiled) < MAX_TILES:
        print(f"  {slug}: only {len(tiled)} textured mats")

    # select primary paint material
    def is_candidate_paint(gi):
        m = gmats[gi]
        nm = names[gi].lower()
        full = fulls[gi].lower()
        if classes[gi] != "body":
            return False
        if any(w in full for w in ("carbon", "glass", "wheel", "tire", "tyre", "interior", "cockpit",
                                    "chassis", "engine", "brake", "caliper", "undercarriage", "chrome",
                                    "trim", "piano", "badge", "grille", "light", "black_paint")):
            return False
        if nm.endswith("_sec") or "_sec" in nm or "secondary" in nm:
            return False
        return True

    paint_c = []
    for gi in range(len(gmats)):
        if not is_candidate_paint(gi):
            continue
        full = fulls[gi].lower()
        m = gmats[gi]
        cc = m.get("extensions", {}).get("KHR_materials_clearcoat", {}).get("clearcoatFactor", 0.0)
        if "paint" in full:
            paint_c.append((area_by_g[gi] + 1e-6, gi))
        elif cc > 0.2:
            paint_c.append((area_by_g[gi] * 0.8, gi))
        elif "body" in set(norm_tokens(names[gi].lower())):
            paint_c.append((area_by_g[gi] * 0.5, gi))
        elif "ext" in set(norm_tokens(names[gi].lower())) or "exterior" in set(norm_tokens(names[gi].lower())):
            paint_c.append((area_by_g[gi] * 0.9, gi))
    paint_g = max(paint_c)[1] if paint_c else None
    if paint_g is None:
        # fallback: largest non-wheel opaque body material with a strong base color
        best = None
        for gi in range(len(gmats)):
            if classes[gi] != "body" or not is_candidate_paint(gi):
                continue
            if area_by_g[gi] > (best[0] if best else 0.0):
                best = (area_by_g[gi], gi)
        paint_g = best[1] if best else None
    if paint_g is None:
        print(f"  WARN {slug}: no paint material found")
    else:
        print(f"  {slug}: paint={names[paint_g][:44]}")


    # atlases
    atlas_img = Image.new("RGB", (ATLAS, ATLAS), (0, 0, 0))
    for gi, (ti, img) in tiled.items():
        im = tc.image(img).resize((TILE, TILE), Image.Resampling.LANCZOS)
        atlas_img.paste(im, ((ti % GRID) * TILE, (ti // GRID) * TILE))
    out_dir = os.path.join(OUT, base)
    os.makedirs(out_dir, exist_ok=True)
    webp_rel = f"{base}/{car_id}.webp"
    atlas_img.save(os.path.join(OUT, webp_rel), "WEBP", quality=88, method=4)

    # per material props
    mat_col = np.ones((len(gmats), 4), dtype=np.float32)
    mat_mr = np.ones((len(gmats), 2), dtype=np.float32)
    mat_flags = np.zeros(len(gmats), dtype=np.uint8)
    mat_tex = [None] * len(gmats)
    for gi, m in enumerate(gmats):
        pbr = m.get("pbrMetallicRoughness", {})
        base_col = pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0])
        rgb = np.array(base_col[:3], dtype=np.float32)
        metal = float(pbr.get("metallicFactor", 1.0))
        rough = float(pbr.get("roughnessFactor", 1.0))
        mrtex = tc.tex_image(pbr.get("metallicRoughnessTexture"))
        if mrtex is not None:
            mr_r, mr_m = tc.mean_mr(mrtex)
            rough *= mr_r
            metal *= mr_m
        tref = pbr.get("baseColorTexture")
        img = tc.tex_image(tref) if tref is not None else None
        is_tiled = gi in tiled
        if gi == paint_g and slug in STOCK_PAINT:
            rgb = np.array(STOCK_PAINT[slug], dtype=np.float32)
        elif is_tiled:
            mat_tex[gi] = tref
        elif img is not None:
            rgb = rgb * tc.mean_color(img)
        if is_tiled:
            mat_tex[gi] = tref
        mat_col[gi, :3] = np.clip(rgb, 0.0, 1.0)
        mat_mr[gi] = np.clip([metal, rough], 0.0, 1.0)
        if classes[gi] == "wheel":
            mat_mr[gi, 1] = max(mat_mr[gi, 1], 0.55)
            wov = WHEEL_OVERRIDE.get(slug)
            if wov and wov.get("gi") == gi:
                mat_mr[gi] = [wov["metal"], max(wov["rough"], 0.35)]
                mat_col[gi, :3] = np.clip(rgb * np.array(wov["tint"], dtype=np.float32), 0.0, 1.0)
        emis = m.get("emissiveFactor")
        ctx = fulls[gi].lower() + " " + " ".join(sorted(mat_nodes[gi])).lower()
        toks = norm_tokens(ctx)
        red = red_like(base_col, names[gi].lower())
        lights = any(
            t.startswith(("light", "lamp", "brake", "signal", "drl", "daylight", "blinker", "indicator", "emiss", "glow"))
            or t.endswith(("light", "lights", "lamp", "lamps"))
            or t in ("led", "leds", "display")
            for t in toks
        )
        em_on = lights and gi != paint_g
        if emis is not None and max(emis) > 0.01 and em_on:
            et = m.get("emissiveTexture")
            if et is not None:
                im = tc.image(tc.tex_image(et)).resize((16, 16), Image.Resampling.BILINEAR)
                arr = np.asarray(im, dtype=np.float32) / 255.0
                em_on = float(arr.reshape(-1, 3).mean()) > 0.03
        cc = gi == paint_g
        mat_flags[gi] = pack_flags(is_tiled, False, cc, em_on)

    # build parts
    out_parts = []
    for k in range(6):
        pos, nrm, uv, mat, idx, area = parts_np[k]
        n = len(pos)
        if k == 1:
            col = np.ones((n, 4), dtype=np.float32)
            mr = np.ones((n, 2), dtype=np.float32)
            flags = np.zeros(n, dtype=np.uint8)
            out_uv = np.zeros((n, 2), dtype=np.float32)
            idx = idx.astype(np.int64)
        else:
            gv = slot_g[mat]
            col = np.ones((n, 4), dtype=np.float32)
            mr = np.ones((n, 2), dtype=np.float32)
            flags = np.zeros(n, dtype=np.uint8)
            out_uv = np.zeros((n, 2), dtype=np.float32)
            for gi in np.unique(gv):
                if gi < 0:
                    continue
                sel = gv == gi
                col[sel] = mat_col[gi]
                mr[sel] = mat_mr[gi]
                flags[sel] = mat_flags[gi]
                if gi in tiled:
                    ti, _img = tiled[gi]
                    uvt = apply_tt(uv[sel], (mat_tex[gi] or {}).get("extensions", {}).get("KHR_texture_transform"))
                    cu, cv = tiled_clamp.get(gi, (True, True))
                    u = np.clip(uvt[:, 0], 0.0, 1.0) if cu else uvt[:, 0] - np.floor(uvt[:, 0])
                    v = np.clip(uvt[:, 1], 0.0, 1.0) if cv else uvt[:, 1] - np.floor(uvt[:, 1])
                    eps = 0.5 / TILE
                    u = np.clip(u, eps, 1.0 - eps)
                    v = np.clip(v, eps, 1.0 - eps)
                    out_uv[sel, 0] = (ti % GRID + u) / GRID
                    out_uv[sel, 1] = (ti // GRID + v) / GRID
            idx = idx.astype(np.int64)
            dgi = DROP_GI.get(slug)
            if dgi and len(idx):
                tri = idx.reshape(-1, 3)
                drp = np.isin(slot_g[mat[idx.reshape(-1, 3)[:, 0]]], list(dgi))
                idx = tri[~drp].reshape(-1)
        assert len(pos) <= 65535, f"{slug} part {k}: too many verts {len(pos)}"
        assert len(idx) >= 3, f"{slug} part {k}: empty geometry"
        out_parts.append({
            "pos": pos, "nrm": nrm, "uv": out_uv, "col": col, "mr": mr, "flags": flags,
            "idx": idx, "pivot": d["pivots"][k - 2].copy() if k >= 2 else np.zeros(3, dtype=np.float32),
        })
    vcar = build_vcar(out_parts)
    vname = f"{base}/{car_id}.vcar"
    open(os.path.join(OUT, vname), "wb").write(vcar)
    wpos = [p["pos"] + (p["pivot"][None, :] if i in (2, 3, 4, 5) else 0.0) for i, p in enumerate(out_parts)]
    xs = np.concatenate([w[:, 0] for w in wpos])
    ys = np.concatenate([w[:, 1] for w in wpos])
    zs = np.concatenate([w[:, 2] for w in wpos])
    size = [round(float(zs.max() - zs.min()), 2), round(float(ys.max() - ys.min()), 2), round(float(xs.max() - xs.min()), 2)]
    credit = credits[slug]
    # update manifest car
    hit = None
    for b in manifest["bases"]:
        if b["id"] != base:
            continue
        for c in b["cars"]:
            if c["key"] == key:
                hit = c
                break
    if hit is None:
        print(f"  WARN manifest key {key} not found")
        return False
    old_model = hit.get("model")
    hit.update({
        "id": car_id, "name": car_name, "blurb": blurb,
        "model": vname, "tex": webp_rel, "detail": None,
        "tris": int(total_tris), "size": size,
        "source": f"Sketchfab / supercar3d/supercar_3D_asssets ({credit['path']})",
        "author": credit["author"],
        "license": credit["license_spdx"],
    })
    if old_model and old_model != vname and "/" in old_model:
        p = os.path.join(OUT, old_model)
        if os.path.exists(p):
            os.remove(p)
    print(f"{key} {vname:24s} tris={total_tris:5d} size={size} vcar={len(vcar)/1024:5.1f}KB tex={os.path.getsize(os.path.join(OUT, webp_rel))/1024:4.0f}KB tiled={len(tiled)}")
    return True


def parse_license(txt):
    m = re.search(r'^"(.+?)"\s*\((https://skfb\.ly/\w+)\)\s*by\s+(.+?)\s+is licensed under\s+(.+?)\.?$', txt.split("\n")[0].strip())
    if not m:
        return {"title": "", "url": "", "author": "unknown", "license": "CC-BY-4.0", "license_spdx": "CC-BY-4.0"}
    lic = m.group(4)
    spdx = "CC-BY-SA-4.0" if "ShareAlike" in lic or "by-sa" in lic else "CC-BY-4.0"
    author = re.sub(r"\s+", " ", m.group(3)).strip()
    return {"title": m.group(1), "url": m.group(2), "author": author, "license": lic, "license_spdx": spdx}


def main():
    args = set(sys.argv[1:])
    mpath = os.path.join(OUT, "manifest.json")
    manifest = json.load(open(mpath, encoding="utf-8"))
    for b in manifest["bases"]:
        if b["id"] in BASE_META:
            b.update(BASE_META[b["id"]])
    lic_raw = json.load(open(os.path.join(ROOT, "assets", "car_licenses.json"), encoding="utf-8"))
    credits = {}
    for slug, info in lic_raw.items():
        p = parse_license(info["license"])
        p["path"] = info["path"]
        credits[slug] = p
    done = 0
    for key, slug, base, car_id, name, blurb in CARS:
        if args and slug not in args:
            continue
        if build_car(key, slug, base, car_id, name, blurb, manifest, credits):
            done += 1
    # clean stale files in base dirs + write CREDITS
    keep_by_base = {}
    for key, slug, base, car_id, name, blurb in CARS:
        keep_by_base.setdefault(base, set()).update({f"{car_id}.vcar", f"{car_id}.webp"})
    for base, keep in keep_by_base.items():
        bdir = os.path.join(OUT, base)
        if not os.path.isdir(bdir):
            continue
        for fn in os.listdir(bdir):
            if fn not in keep and not args:
                os.remove(os.path.join(bdir, fn))
    if not args:
        json.dump(manifest, open(mpath, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
        lines = [
            "# Машины: атрибуция 3D-моделей",
            "",
            "Все модели взяты из репозитория [supercar3d/supercar_3D_asssets](https://github.com/supercar3d/supercar_3D_asssets) (fan-made коллекция, исходники — Sketchfab, преимущественно CC BY 4.0).",
            "Модели модифицированы для игры: объединены части, упрощена сетка, запечён атлас текстур.",
            "",
            "| Ключ | Машина | Оригинал | Автор | Лицензия |",
            "|---:|---|---|---|---|",
        ]
        for key, slug, base, car_id, name, blurb in CARS:
            c = credits[slug]
            lic = c["license_spdx"]
            link = f"[{c['title']}]({c['url']})" if c["url"] else c["title"]
            lines.append(f"| {key} | {name} | {link} | {c['author']} | {lic} |")
        lines += [
            "",
            "## Примечания",
            "- BMW M2/M3/M4, Ferrari F40, McLaren Elva содержат пометку «This model has been modified for use in this application» в исходном license.txt.",
            "- Porsche 911 Carrera 4S распространяется под CC BY-SA 4.0 (share-alike): при публикации производных ассетов сохраняйте ту же лицензию.",
            "- Названия марок и моделей — товарные знаки их владельцев; проект не аффилирован с автопроизводителями.",
            "- Для коммерческого релиза рекомендуется заменить/перепроверить лицензии у авторов моделей на Sketchfab.",
        ]
        open(os.path.join(OUT, "CREDITS.md"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print("cars built:", done)


if __name__ == "__main__":
    main()
