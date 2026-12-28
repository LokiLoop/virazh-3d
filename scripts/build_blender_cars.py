#!/usr/bin/env python3
"""Converts procedural Blender car GLBs (scripts/blender/car_gen.py) into .vcar assets.

Source GLBs live in assets/blender-cars/<base>-<id>.glb (Y-up, front +Z, left +X,
no node rotation/scale, textureless PBR materials), which already matches the
.vcar convention, so no axis flip is needed.

Outputs: web/public/assets/cars/<base>/<id>.vcar, web/public/assets/cars/white.webp
(shared 1x1 white base map; paint comes from per-vertex baseColorFactor) and
updated model fields in web/public/assets/cars/manifest.json.

Usage: python3 scripts/build_blender_cars.py
"""
import json
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_cars import PARTS, ROOT, OUT, parse_glb, accessor, build_vcar, clamp01, pack_flags

SRC = os.path.join(ROOT, "assets", "blender-cars")
WHEELS = ("wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr")


def load_car(path):
    j, blob = parse_glb(path)
    assert not j.get("images"), "expected a textureless GLB"
    parts = {
        k: {"pos": [], "nrm": [], "uv": [], "col": [], "mr": [], "flags": [], "idx": [],
            "pivot": np.zeros(3, dtype=np.float32), "nverts": 0}
        for k in PARTS
    }
    nodes = [n for n in j["nodes"] if "mesh" in n]
    for node in nodes:
        name = node.get("name", "")
        suffix = name.rsplit("_", 1)[-1] if "_" in name else ""
        if suffix in ("fl", "fr", "rl", "rr") and name.endswith("_wheel_" + suffix):
            wheel_key = "wheel_" + suffix
        else:
            assert name.endswith("_body"), f"unexpected node {name}"
            wheel_key = None
        assert "rotation" not in node and "scale" not in node, f"unexpected transform on {name}"
        t = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float32)
        if wheel_key:
            parts[wheel_key]["pivot"] = t
        mesh = j["meshes"][node["mesh"]]
        for pr in mesh["primitives"]:
            mat = j["materials"][pr["material"]]
            mname = mat.get("name", "")
            part = wheel_key if wheel_key else ("glass" if mname == "glass" else "body")
            pos = accessor(j, blob, pr["attributes"]["POSITION"]).astype(np.float32)
            nrm = accessor(j, blob, pr["attributes"]["NORMAL"]).astype(np.float32)
            idx = accessor(j, blob, pr["indices"]).astype(np.int64).reshape(-1)
            pbr = mat.get("pbrMetallicRoughness", {})
            f = list(pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0]))
            rgb = np.array(f[:3], dtype=np.float32)
            metal = float(pbr.get("metallicFactor", 1.0))
            rough = float(pbr.get("roughnessFactor", 1.0))
            emis = mat.get("emissiveFactor")
            em = clamp01(max(emis)) if emis else 0.0
            clearcoat = "KHR_materials_clearcoat" in mat.get("extensions", {})
            flags = pack_flags(False, False, clearcoat, em > 0.01)
            p = parts[part]
            p["pos"].append(pos)
            p["nrm"].append(nrm)
            p["uv"].append(np.zeros((len(pos), 2), dtype=np.float32))
            p["col"].append(np.tile(np.array([rgb[0], rgb[1], rgb[2], 1.0], dtype=np.float32), (len(pos), 1)))
            p["mr"].append(np.tile(np.array([metal, rough], dtype=np.float32), (len(pos), 1)))
            p["flags"].append(np.full(len(pos), flags, dtype=np.uint8))
            p["idx"].append(idx + p["nverts"])
            p["nverts"] += len(pos)

    out = []
    min_y = 1e9
    for k in PARTS:
        p = parts[k]
        assert p["nverts"] > 0, f"empty part {k}"
        pos = np.concatenate(p["pos"])
        nrm = np.concatenate(p["nrm"])
        idx = np.concatenate(p["idx"])
        assert len(pos) <= 65535, f"too many vertices for u16 indices: {k} {len(pos)}"
        if k in WHEELS:
            min_y = min(min_y, float((pos[:, 1] + p["pivot"][1]).min()))
        else:
            min_y = min(min_y, float(pos[:, 1].min()))
        out.append({
            "pos": pos, "nrm": nrm, "uv": np.concatenate(p["uv"]), "col": np.concatenate(p["col"]),
            "mr": np.concatenate(p["mr"]), "flags": np.concatenate(p["flags"]).astype(np.uint8),
            "idx": idx, "pivot": p["pivot"].copy(),
        })

    shift = np.array([0.0, -min_y, 0.0], dtype=np.float32)
    if abs(min_y) > 1e-4:
        for k, pt in zip(PARTS, out):
            if k in WHEELS:
                pt["pivot"] = pt["pivot"] + shift
            else:
                pt["pos"] = pt["pos"] + shift[None, :]
    return out


def main():
    mpath = os.path.join(OUT, "manifest.json")
    manifest = json.load(open(mpath, encoding="utf-8"))
    white = os.path.join(OUT, "white.webp")
    Image.new("RGBA", (1, 1), (255, 255, 255, 255)).save(white, "WEBP", lossless=True)
    total = 0
    for b in manifest["bases"]:
        bdir = os.path.join(OUT, b["id"])
        os.makedirs(bdir, exist_ok=True)
        for c in b["cars"]:
            slug = f"{b['id']}-{c['id']}"
            parts = load_car(os.path.join(SRC, slug + ".glb"))
            tris = sum(len(p["idx"]) // 3 for p in parts)
            vcar = build_vcar(parts)
            vname = f"{b['id']}/{c['id']}.vcar"
            open(os.path.join(OUT, vname), "wb").write(vcar)
            wpos = [p["pos"] + (p["pivot"][None, :] if PARTS[i] in WHEELS else 0.0) for i, p in enumerate(parts)]
            xs = np.concatenate([w[:, 0] for w in wpos])
            ys = np.concatenate([w[:, 1] for w in wpos])
            zs = np.concatenate([w[:, 2] for w in wpos])
            c["model"] = vname
            c["tex"] = "white.webp"
            c["detail"] = None
            c["tris"] = tris
            c["size"] = [round(float(zs.max() - zs.min()), 2), round(float(ys.max() - ys.min()), 2),
                         round(float(xs.max() - xs.min()), 2)]
            c["source"] = "Blender procedural generator (scripts/blender/car_gen.py)"
            c["author"] = "virazh3d"
            c["license"] = "CC0-1.0"
            total += 1
            print(f"{c['key']:2d} {vname:26s} tris={tris:5d} vcar={len(vcar)/1024:6.1f}KB size={c['size']}")
        keep = {f"{c['id']}.vcar" for c in b["cars"]}
        for fn in os.listdir(bdir):
            if fn not in keep:
                os.remove(os.path.join(bdir, fn))
    json.dump(manifest, open(mpath, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("cars:", total)


if __name__ == "__main__":
    main()
