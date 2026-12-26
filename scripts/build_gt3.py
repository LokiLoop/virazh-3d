#!/usr/bin/env python3
"""Builds the Kestrel GT3 liveries (.vcar) from the Solstice GT3 Blender export.

Source: https://github.com/SamG-Coder/solstice-racing (MIT, Copyright 2026 SamG-Coder)
  tools/blender/gt3r/make.py -> make_lite.py produces a flat, textureless GLB
  (all nodes at scene root, 28 material slots, no images).

Usage: python3 scripts/build_gt3.py [path/to/gt3r_lite.glb]
       default source: assets/cars-src/gt3r.glb
Outputs: web/public/assets/cars/kestrel/<id>.vcar + gt3.webp (1x1 white),
         manifest entries appended/replaced in web/public/assets/cars/manifest.json.

.vcar layout is shared with build_cars.py (quantize_part / build_vcar):
  front of the car is +Z (source GLB has front at -Z -> rotate 180 deg about Y),
  wheels store pivot-relative vertices in car space, everything else (body,
  glass, calipers, mirrors, interior) is merged into body/glass parts.
"""
import json
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_cars import PARTS, ROOT, OUT, parse_glb, accessor, quantize_part, build_vcar, clamp01, pack_flags

CATALOG = os.path.join(ROOT, "assets", "catalog.json")
DEFAULT_SRC = os.path.join(ROOT, "assets", "cars-src", "gt3r.glb")
WHEELS = ("wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr")

# baseColorFactor overrides in linear RGB (glTF space). Solstice's own default is
# paint 0.82 grey with 0.62,0.02,0.025 red accent; livery 1 keeps that combination
# in pearl white, livery 2 goes midnight blue with cyan.
LIVERIES = {
    "gt3": {"paint": (0.80, 0.79, 0.76), "accent": (0.62, 0.02, 0.025)},
    "gt3s": {"paint": (0.012, 0.035, 0.15), "accent": (0.03, 0.55, 0.72)},
}


def quat_rotate(v, q):
    x, y, z, w = q
    u = np.array([x, y, z], dtype=np.float32)
    return v + 2.0 * np.cross(u, np.cross(u, v) + w * v)


def flip_y(v):
    return v * np.array([-1.0, 1.0, -1.0], dtype=np.float32)


def load_gt3(path, livery):
    j, blob = parse_glb(path)
    assert not j.get("images"), "expected a textureless GLB"
    parts = {k: {"pos": [], "nrm": [], "uv": [], "col": [], "mr": [], "flags": [], "idx": [], "pivot": np.zeros(3), "nverts": 0} for k in PARTS}
    paint = np.array(livery["paint"], dtype=np.float32)
    accent = np.array(livery["accent"], dtype=np.float32)

    def node_category(name):
        if name in WHEELS:
            return name
        if name.startswith("glass") or name.startswith("lens"):
            return "glass"
        return "body"

    for node in j["nodes"]:
        if "mesh" not in node:
            continue
        name = node.get("name", "")
        part = node_category(name)
        is_wheel = part in WHEELS
        t = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float32)
        q = node.get("rotation")
        assert "scale" not in node, f"unsupported scale on {name}"
        if is_wheel:
            assert q is not None or name in ("wheel_fr", "wheel_rr"), f"unexpected wheel transform {name}"
            parts[part]["pivot"] = flip_y(t)
        mesh = j["meshes"][node["mesh"]]
        for pr in mesh["primitives"]:
            mat = j["materials"][pr["material"]]
            mname = mat.get("name", "")
            pos = accessor(j, blob, pr["attributes"]["POSITION"]).astype(np.float32)
            nrm = accessor(j, blob, pr["attributes"]["NORMAL"]).astype(np.float32)
            idx = accessor(j, blob, pr["indices"]).astype(np.int64).reshape(-1)
            if q is not None:
                pos = quat_rotate(pos, q)
                nrm = quat_rotate(nrm, q)
            if is_wheel:
                pos = flip_y(pos)
            else:
                pos = flip_y(pos + t[None, :])
            nrm = flip_y(nrm)
            pbr = mat.get("pbrMetallicRoughness", {})
            f = list(pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0]))
            rgb = np.array(f[:3], dtype=np.float32)
            if mname == "paint":
                rgb = paint
            elif mname == "accent":
                rgb = accent
            elif mname == "caliper":
                rgb = accent * 0.85
            metal = pbr.get("metallicFactor", 1.0)
            rough = pbr.get("roughnessFactor", 1.0)
            emis = mat.get("emissiveFactor")
            em = clamp01(max(emis)) if emis else 0.0
            clearcoat = "KHR_materials_clearcoat" in mat.get("extensions", {}) or mname == "paint"
            flags = pack_flags(False, False, clearcoat, em > 0.01)
            col = np.tile(np.array([rgb[0], rgb[1], rgb[2], 1.0], dtype=np.float32), (len(pos), 1))
            uv = np.zeros((len(pos), 2), dtype=np.float32)
            parts[part]["pos"].append(pos)
            parts[part]["nrm"].append(nrm)
            parts[part]["uv"].append(uv)
            parts[part]["col"].append(col)
            parts[part]["mr"].append(np.tile(np.array([metal, rough], dtype=np.float32), (len(pos), 1)))
            parts[part]["flags"].append(np.full(len(pos), flags, dtype=np.uint8))
            parts[part]["idx"].append(idx + parts[part]["nverts"])
            parts[part]["nverts"] += len(pos)

    out = []
    min_y = 1e9
    for k in PARTS:
        p = parts[k]
        assert p["nverts"] > 0, f"empty part {k}"
        pos = np.concatenate(p["pos"])
        nrm = np.concatenate(p["nrm"])
        uv = np.concatenate(p["uv"])
        col = np.concatenate(p["col"])
        mr = np.concatenate(p["mr"])
        flags = np.concatenate(p["flags"]).astype(np.uint8)
        idx = np.concatenate(p["idx"])
        assert len(pos) <= 65535, f"too many vertices for u16 indices: {k} {len(pos)}"
        if k in WHEELS:
            min_y = min(min_y, float((pos[:, 1] + p["pivot"][1]).min()))
        else:
            min_y = min(min_y, float(pos[:, 1].min()))
        out.append({"pos": pos, "nrm": nrm, "uv": uv, "col": col, "mr": mr, "flags": flags, "idx": idx, "pivot": p["pivot"].copy()})

    shift = np.array([0.0, -min_y, 0.0], dtype=np.float32)
    if abs(min_y) > 1e-4:
        for k, pt in zip(PARTS, out):
            if k in WHEELS:
                pt["pivot"] = pt["pivot"] + shift
            else:
                pt["pos"] = pt["pos"] + shift[None, :]
    return out


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_SRC
    cat = json.load(open(CATALOG, encoding="utf-8"))
    base = next((b for b in cat["bases"] if b["id"] == "kestrel"), None)
    assert base is not None, "catalog is missing the kestrel base"
    mpath = os.path.join(OUT, "manifest.json")
    manifest = json.load(open(mpath, encoding="utf-8"))
    manifest["bases"] = [b for b in manifest["bases"] if b["id"] != "kestrel"]
    next_key = max(c["key"] for b in manifest["bases"] for c in b["cars"]) + 1

    kdir = os.path.join(OUT, "kestrel")
    os.makedirs(kdir, exist_ok=True)
    Image.new("RGBA", (1, 1), (255, 255, 255, 255)).save(os.path.join(kdir, "gt3.webp"), "WEBP", lossless=True)

    mb = {"id": base["id"], "name": base["name"], "tagline": base["tagline"], "accent": base["accent"], "cars": []}
    for car in base["cars"]:
        livery = LIVERIES.get(car["id"])
        assert livery is not None, f"no livery for {car['id']}"
        parts = load_gt3(src, livery)
        tris = sum(len(p["idx"]) // 3 for p in parts)
        vcar = build_vcar(parts)
        vname = f"kestrel/{car['id']}.vcar"
        open(os.path.join(OUT, vname), "wb").write(vcar)
        wpos = [p["pos"] + (p["pivot"][None, :] if PARTS[i] in WHEELS else 0.0) for i, p in enumerate(parts)]
        xs = np.concatenate([w[:, 0] for w in wpos])
        ys = np.concatenate([w[:, 1] for w in wpos])
        zs = np.concatenate([w[:, 2] for w in wpos])
        entry = {
            "id": car["id"],
            "key": next_key,
            "name": car["name"],
            "class": car["class"],
            "price": car["price"],
            "stats": car["stats"],
            "blurb": car["blurb"],
            "model": vname,
            "tex": "kestrel/gt3.webp",
            "detail": None,
            "tris": tris,
            "size": [round(float(zs.max() - zs.min()), 2), round(float(ys.max() - ys.min()), 2), round(float(xs.max() - xs.min()), 2)],
            "source": "https://github.com/SamG-Coder/solstice-racing",
            "author": "SamG-Coder",
            "license": "MIT",
        }
        mb["cars"].append(entry)
        print(f"{next_key:2d} {vname} tris={tris} vcar={len(vcar)/1024/1024:.2f}MB size={entry['size']}")
        next_key += 1
    manifest["bases"].append(mb)
    json.dump(manifest, open(mpath, "w", encoding="utf-8"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
