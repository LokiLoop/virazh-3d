#!/usr/bin/env python3
"""Converts Grab3D CC0 car GLBs into compact web assets for ВИРАЖ 3D.

Input:  assets/catalog.json + assets/cars-src/<slug>.glb
Output: web/public/assets/cars/<base>/<car>.vcar + .webp + manifest.json

.vcar layout (little endian):
  magic "VCAR", u32 version=1, u32 part_count=6
  per part: f32 center[3], f32 half[3], f32 pivot[3], u32 n_verts, u32 n_idx
  parts in order: body, glass, wheel_fl, wheel_fr, wheel_rl, wheel_rr
  then per part: n_verts * 20-byte vertex, n_idx * u16 index
  vertex: i16 qpos[3], u16 pad, i8 normal[3], u8 flags, u16 uv[2], u8 rgba[4]
  flags: bit0 = sample body texture, bit1 = emissive
"""
import io
import json
import math
import os
import struct
import sys

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CATALOG = os.path.join(ROOT, "assets", "catalog.json")
SRC = os.path.join(ROOT, "assets", "cars-src")
OUT = os.path.join(ROOT, "web", "public", "assets", "cars")
TEX_SIZE = 512
PARTS = ["body", "glass", "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"]

CTYPE = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}


def parse_glb(path):
    data = open(path, "rb").read()
    magic, ver, total = struct.unpack_from("<4sII", data, 0)
    assert magic == b"glTF" and ver == 2, "not a GLB v2"
    off = 12
    jlen, jtype = struct.unpack_from("<II", data, off)
    assert jtype == 0x4E4F534A
    j = json.loads(data[off + 8 : off + 8 + jlen])
    off += 8 + jlen
    blen, btype = struct.unpack_from("<II", data, off)
    assert btype == 0x004E4942
    blob = data[off + 8 : off + 8 + blen]
    return j, blob


def accessor(j, blob, idx):
    a = j["accessors"][idx]
    bv = j["bufferViews"][a["bufferView"]]
    dt = CTYPE[a["componentType"]]
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    count = a["count"]
    base = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    stride = bv.get("byteStride") or (np.dtype(dt).itemsize * ncomp)
    raw = np.frombuffer(blob, dtype=np.uint8, count=(count - 1) * stride + np.dtype(dt).itemsize * ncomp, offset=base)
    if stride == np.dtype(dt).itemsize * ncomp:
        arr = raw.view(dt).reshape(count, ncomp) if ncomp > 1 else raw.view(dt).copy()
    else:
        rows = np.lib.stride_tricks.as_strided(raw, shape=(count, np.dtype(dt).itemsize * ncomp), strides=(stride, 1))
        arr = np.frombuffer(np.ascontiguousarray(rows).tobytes(), dtype=dt).reshape(count, ncomp)
    return np.asarray(arr)


def image_bytes(j, blob, image_idx):
    im = j["images"][image_idx]
    bv = j["bufferViews"][im["bufferView"]]
    o = bv.get("byteOffset", 0)
    return blob[o : o + bv["byteLength"]]


def material_tex_image(j, mat):
    pbr = mat.get("pbrMetallicRoughness", {})
    tex = pbr.get("baseColorTexture")
    if not tex:
        return None, None
    t = j["textures"][tex["index"]]
    src = t.get("source")
    info = j["images"][src]
    return src, info


def srgb_to_lin(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def mean_linear_color(j, blob, image_idx):
    im = Image.open(io.BytesIO(image_bytes(j, blob, image_idx))).convert("RGB")
    arr = np.asarray(im, dtype=np.float32) / 255.0
    lin = np.where(arr <= 0.04045, arr / 12.92, ((arr + 0.055) / 1.055) ** 2.4)
    return lin.reshape(-1, 3).mean(axis=0)


def load_car(path):
    j, blob = parse_glb(path)
    nodes = j["nodes"]
    by_suffix = {}
    for n in nodes:
        name = n.get("name", "")
        for key in ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr", "windows", "body"]:
            if name.endswith("_" + key):
                by_suffix[key] = n
    for key in ["body", "windows", "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"]:
        assert key in by_suffix, f"missing node {key} in {path}"
        n = by_suffix[key]
        assert "rotation" not in n and "scale" not in n, "unsupported node transform"

    # body texture: basecolor image of the body mesh material
    body_mat = None
    body_mesh = j["meshes"][by_suffix["body"]["mesh"]]
    for pr in body_mesh["primitives"]:
        body_mat = j["materials"][pr["material"]]
    body_img_idx = None
    if body_mat is not None:
        body_img_idx, _ = material_tex_image(j, body_mat)
    if body_img_idx is None:
        # fallback: image named *basecolor*
        for i, im in enumerate(j.get("images", [])):
            if "basecolor" in im.get("name", ""):
                body_img_idx = i
                break
    assert body_img_idx is not None, "no body basecolor image"

    parts = {k: {"pos": [], "nrm": [], "uv": [], "col": [], "flags": [], "idx": [], "pivot": np.zeros(3), "nverts": 0} for k in PARTS}

    def add_node(node, part, textured):
        tr = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float32)
        if part.startswith("wheel"):
            parts[part]["pivot"] = tr.astype(np.float32)
        else:
            parts[part]["pivot"] = np.zeros(3, dtype=np.float32)
        mesh = j["meshes"][node["mesh"]]
        for pr in mesh["primitives"]:
            mat = j["materials"][pr["material"]]
            pos = accessor(j, blob, pr["attributes"]["POSITION"]).astype(np.float32)
            nrm = accessor(j, blob, pr["attributes"]["NORMAL"]).astype(np.float32)
            uv = accessor(j, blob, pr["attributes"]["TEXCOORD_0"]).astype(np.float32)
            idx = accessor(j, blob, pr["indices"]).astype(np.int64).reshape(-1)
            pbr = mat.get("pbrMetallicRoughness", {})
            f = pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0])
            if part.startswith("wheel") and "tire" in mat.get("name", "") and not textured:
                # tire texture is a tiny tread strip: bake its average colour
                t_idx, _ = material_tex_image(j, mat)
                if t_idx is not None:
                    c = mean_linear_color(j, blob, t_idx)
                    f = [float(c[0]), float(c[1]), float(c[2]), 1.0]
            flags = (1 if textured else 0) | (2 if mat.get("emissiveFactor") and any(mat["emissiveFactor"]) else 0)
            if not textured and not part.startswith("wheel"):
                # node translation is baked for rigid parts; wheels stay local to their pivot
                pos = pos + tr[None, :]
            parts[part]["pos"].append(pos)
            parts[part]["nrm"].append(nrm)
            parts[part]["uv"].append(uv)
            parts[part]["col"].append(np.tile(np.array(f, dtype=np.float32), (len(pos), 1)))
            parts[part]["flags"].append(np.full(len(pos), flags, dtype=np.uint8))
            parts[part]["idx"].append(idx + parts[part]["nverts"])
            parts[part]["nverts"] += len(pos)

    add_node(by_suffix["body"], "body", True)
    add_node(by_suffix["windows"], "glass", False)
    for w in ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"]:
        add_node(by_suffix[w], w, False)

    out_parts = []
    min_y = 1e9
    for k in PARTS:
        p = parts[k]
        pos = np.concatenate(p["pos"]).astype(np.float32)
        nrm = np.concatenate(p["nrm"]).astype(np.float32)
        uv = np.concatenate(p["uv"]).astype(np.float32)
        col = np.concatenate(p["col"]).astype(np.float32)
        flags = np.concatenate(p["flags"]).astype(np.uint8)
        idx = np.concatenate(p["idx"]).astype(np.int64)
        assert len(pos) < 65535, "too many vertices for u16 indices"
        if not k.startswith("wheel"):
            min_y = min(min_y, float(pos[:, 1].min()))
        else:
            min_y = min(min_y, float((pos[:, 1] + p["pivot"][1]).min()))
        out_parts.append({"pos": pos, "nrm": nrm, "uv": uv, "col": col, "flags": flags, "idx": idx, "pivot": p["pivot"].copy()})

    # shift so the lowest point rests on y = 0
    shift = np.array([0.0, -min_y, 0.0], dtype=np.float32)
    if abs(min_y) > 1e-4:
        for k, pt in zip(PARTS, out_parts):
            if k.startswith("wheel"):
                pt["pivot"] = pt["pivot"] + shift
            else:
                pt["pos"] = pt["pos"] + shift[None, :]
    return j, blob, body_img_idx, out_parts


def quantize_part(pt):
    pos, nrm, uv, col, flags, idx, pivot = pt["pos"], pt["nrm"], pt["uv"], pt["col"], pt["flags"], pt["idx"], pt["pivot"]
    center = (pos.min(axis=0) + pos.max(axis=0)) * 0.5
    half = np.maximum((pos.max(axis=0) - pos.min(axis=0)) * 0.5, 1e-5)
    qpos = np.round((pos - center[None, :]) / half[None, :] * 32767.0).clip(-32768, 32767).astype(np.int16)
    ln = np.linalg.norm(nrm, axis=1, keepdims=True)
    nrm = nrm / np.maximum(ln, 1e-6)
    qn = np.round(nrm * 127.0).clip(-127, 127).astype(np.int8)
    quv = np.round(np.clip(uv, 0.0, 1.0) * 65535.0).astype(np.uint16)
    qc = np.round(np.clip(col, 0.0, 1.0) * 255.0).astype(np.uint8)
    return center, half, qpos, qn, quv, qc, flags, idx, pivot


def build_vcar(parts):
    q = [quantize_part(p) for p in parts]
    out = bytearray()
    out += b"VCAR" + struct.pack("<II", 1, len(parts))
    for center, half, qpos, qn, quv, qc, flags, idx, pivot in q:
        assert len(idx) % 3 == 0 and idx.max() < len(qpos)
        out += struct.pack("<3f3f3fII", *center, *half, *pivot, len(qpos), len(idx))
    for k, (center, half, qpos, qn, quv, qc, flags, idx, pivot) in enumerate(q):
        for i in range(len(qpos)):
            out += struct.pack(
                "<hhhHbbbBHHBBBB",
                int(qpos[i, 0]), int(qpos[i, 1]), int(qpos[i, 2]), 0,
                int(qn[i, 0]), int(qn[i, 1]), int(qn[i, 2]), int(flags[i]),
                int(quv[i, 0]), int(quv[i, 1]),
                int(qc[i, 0]), int(qc[i, 1]), int(qc[i, 2]), int(qc[i, 3]),
            )
        out += idx.astype("<u2").tobytes()
    return bytes(out)


def build_texture(j, blob, img_idx, out_path):
    im = Image.open(io.BytesIO(image_bytes(j, blob, img_idx))).convert("RGB")
    im = im.resize((TEX_SIZE, TEX_SIZE), Image.Resampling.LANCZOS)
    im.save(out_path, "WEBP", quality=82, method=4)


def main():
    cat = json.load(open(CATALOG, encoding="utf-8"))
    os.makedirs(OUT, exist_ok=True)
    manifest = {"bases": []}
    key = 0
    total_vcar = 0
    for base in cat["bases"]:
        bdir = os.path.join(OUT, base["id"])
        os.makedirs(bdir, exist_ok=True)
        mb = {"id": base["id"], "name": base["name"], "tagline": base["tagline"], "accent": base["accent"], "cars": []}
        for car in base["cars"]:
            src = os.path.join(SRC, car["slug"] + ".glb")
            j, blob, img_idx, parts = load_car(src)
            tris = sum(len(p["idx"]) // 3 for p in parts)
            vcar = build_vcar(parts)
            vname = f"{base['id']}/{car['id']}.vcar"
            tname = f"{base['id']}/{car['id']}.webp"
            open(os.path.join(OUT, vname), "wb").write(vcar)
            build_texture(j, blob, img_idx, os.path.join(OUT, tname))
            # dimensions (model space)
            wpos = [p["pos"] + (p["pivot"][None, :] if PARTS[i].startswith("wheel") else 0.0) for i, p in enumerate(parts)]
            xs = np.concatenate([w[:, 0] for w in wpos])
            ys = np.concatenate([w[:, 1] for w in wpos])
            zs = np.concatenate([w[:, 2] for w in wpos])
            mb["cars"].append(
                {
                    "id": car["id"],
                    "key": key,
                    "name": car["name"],
                    "class": car["class"],
                    "price": car["price"],
                    "stats": car["stats"],
                    "blurb": car["blurb"],
                    "model": vname,
                    "tex": tname,
                    "tris": tris,
                    "size": [round(float(zs.max() - zs.min()), 2), round(float(ys.max() - ys.min()), 2), round(float(xs.max() - xs.min()), 2)],
                    "source": f"https://grab3d.com/models/vehicles/{car['slug']}/",
                    "author": "Grab3D",
                    "license": "CC0-1.0",
                }
            )
            total_vcar += len(vcar)
            print(f"{key:2d} {base['id']}/{car['id']:6s} tris={tris:5d} vcar={len(vcar)/1024:6.0f}KB webp={os.path.getsize(os.path.join(OUT, tname))/1024:4.0f}KB size={mb['cars'][-1]['size']}")
            key += 1
        manifest["bases"].append(mb)
    mpath = os.path.join(OUT, "manifest.json")
    json.dump(manifest, open(mpath, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"cars={key} vcar_total={total_vcar/1024:.0f}KB manifest={mpath}")


if __name__ == "__main__":
    main()
