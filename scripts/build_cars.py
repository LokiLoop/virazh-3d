#!/usr/bin/env python3
"""Converts Grab3D CC0 car GLBs into compact web assets for Back to the Future: Трассы Цереры.

Input:  assets/catalog.json + assets/cars-src/<slug>.glb
Output: web/public/assets/cars/<base>/<car>.vcar + _t.webp (basecolor) + _d.webp (detail) + manifest.json

.vcar layout (little endian), version 2:
  magic "VCAR", u32 version=2, u32 part_count=6
  per part: f32 center[3], f32 half[3], f32 pivot[3], u32 n_verts, u32 n_idx
  parts in order: body, glass, wheel_fl, wheel_fr, wheel_rl, wheel_rr
  then per part: n_verts * 20-byte vertex, n_idx * u16 index
  vertex: i16 qpos[3], u8 metal, u8 rough, i8 normal[3], u8 flags, u16 uv[2], u8 rgba[4]
  material word (stored as f32 bits in Vertex::kind):
    bit0 basecolor texture, bit1 detail texture (normal+orm), bit2 clearcoat paint,
    bits 4..11 metallic, bits 12..19 roughness, bits 20..27 emissive

Detail texture layout (2T x T RGB, linear):
  left half  [nx, ny, roughness]   (normal xy encoded 0..1, or 128,128 if no normal map)
  right half [metallic, 0, 0]
"""
import gc
import io
import json
import os
import struct

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CATALOG = os.path.join(ROOT, "assets", "catalog.json")
SRC = os.path.join(ROOT, "assets", "cars-src")
OUT = os.path.join(ROOT, "web", "public", "assets", "cars")
TEX_SIZE = 1024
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


def mat_image(j, tex_ref):
    if not tex_ref:
        return None
    t = j["textures"][tex_ref["index"]]
    return t.get("source")


def mean_linear_color(j, blob, image_idx):
    im = Image.open(io.BytesIO(image_bytes(j, blob, image_idx))).convert("RGB")
    arr = np.asarray(im, dtype=np.float32) / 255.0
    lin = np.where(arr <= 0.04045, arr / 12.92, ((arr + 0.055) / 1.055) ** 2.4)
    return lin.reshape(-1, 3).mean(axis=0)


def clamp01(v):
    return max(0.0, min(1.0, float(v)))


def pack_flags(tex, detail, clearcoat, emissive):
    return (1 if tex else 0) | (2 if detail else 0) | (4 if clearcoat else 0) | (8 if emissive else 0)


def load_car(path):
    j, blob = parse_glb(path)
    by_suffix = {}
    used_names = set()
    mesh_nodes = [n for n in j["nodes"] if "mesh" in n]
    for n in mesh_nodes:
        name = n.get("name", "")
        for key in ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr", "windows", "body"]:
            if name.endswith("_" + key):
                by_suffix[key] = n
                used_names.add(name)
    for key in ["body", "windows", "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"]:
        assert key in by_suffix, f"missing node {key} in {path}"
        n = by_suffix[key]
        assert "rotation" not in n and "scale" not in n, "unsupported node transform"
    # extra rigid body details (tailgate, fog lights, spare wheel, ...)
    extras = [n for n in mesh_nodes if n.get("name", "") not in used_names]

    # body textures from the body node's pbr material
    body_mat = None
    body_mesh = j["meshes"][by_suffix["body"]["mesh"]]
    for pr in body_mesh["primitives"]:
        body_mat = j["materials"][pr["material"]]
    base_img = nrm_img = mr_img = None
    if body_mat is not None:
        pbr = body_mat.get("pbrMetallicRoughness", {})
        base_img = mat_image(j, pbr.get("baseColorTexture"))
        nrm_img = mat_image(j, body_mat.get("normalTexture"))
        mr_img = mat_image(j, pbr.get("metallicRoughnessTexture"))
    if base_img is None:
        for i, im in enumerate(j.get("images", [])):
            if "basecolor" in im.get("name", ""):
                base_img = i
                break
    assert base_img is not None, "no body basecolor image"

    parts = {
        k: {"pos": [], "nrm": [], "uv": [], "col": [], "mr": [], "flags": [], "idx": [], "pivot": np.zeros(3), "nverts": 0}
        for k in PARTS
    }

    def add_node(node, part, allow_detail):
        tr = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float32)
        if part.startswith("wheel"):
            parts[part]["pivot"] = tr.astype(np.float32)
        else:
            parts[part]["pivot"] = np.zeros(3, dtype=np.float32)
        mesh = j["meshes"][node["mesh"]]
        for pr in mesh["primitives"]:
            mat = j["materials"][pr["material"]]
            mname = mat.get("name", "")
            pos = accessor(j, blob, pr["attributes"]["POSITION"]).astype(np.float32)
            nrm = accessor(j, blob, pr["attributes"]["NORMAL"]).astype(np.float32)
            uv = accessor(j, blob, pr["attributes"]["TEXCOORD_0"]).astype(np.float32)
            idx = accessor(j, blob, pr["indices"]).astype(np.int64).reshape(-1)
            pbr = mat.get("pbrMetallicRoughness", {})
            f = list(pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0]))
            metal = pbr.get("metallicFactor", 1.0)
            rough = pbr.get("roughnessFactor", 1.0)
            emis = mat.get("emissiveFactor")
            em = max(emis) if emis else 0.0
            tex_ref = pbr.get("baseColorTexture")
            tex = tex_ref is not None
            detail = False
            clearcoat = False
            if tex:
                img_idx = mat_image(j, tex_ref)
                is_body_tex = allow_detail and img_idx == base_img
                if is_body_tex:
                    detail = nrm_img is not None or mr_img is not None
                    clearcoat = True
                else:
                    # small dedicated strip (tire tread, etc.): bake its mean colour
                    c = mean_linear_color(j, blob, img_idx)
                    f = [float(c[0] * f[0]), float(c[1] * f[1]), float(c[2] * f[2]), 1.0]
                    tex = False
            elif "paint" in mname and not part.startswith("wheel"):
                clearcoat = True
            if not tex and not allow_detail and not part.startswith("wheel"):
                clearcoat = "paint" in mname
            flags = pack_flags(tex, detail, clearcoat, em > 0.01)
            if not part.startswith("wheel"):
                pos = pos + tr[None, :]
            parts[part]["pos"].append(pos)
            parts[part]["nrm"].append(nrm)
            parts[part]["uv"].append(uv)
            parts[part]["col"].append(np.tile(np.array(f, dtype=np.float32), (len(pos), 1)))
            parts[part]["mr"].append(np.tile(np.array([metal, rough], dtype=np.float32), (len(pos), 1)))
            parts[part]["flags"].append(np.full(len(pos), flags, dtype=np.uint8))
            parts[part]["idx"].append(idx + parts[part]["nverts"])
            parts[part]["nverts"] += len(pos)

    add_node(by_suffix["body"], "body", True)
    # clip merging extra nodes into body if vertex budget stays safe
    body_nv = parts["body"]["nverts"]
    extra_nv = 0
    for n in extras:
        for pr in j["meshes"][n["mesh"]]["primitives"]:
            extra_nv += j["accessors"][pr["attributes"]["POSITION"]]["count"]
    if body_nv + extra_nv < 65000:
        for n in extras:
            add_node(n, "body", False)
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
        mat = np.concatenate(p["mr"]).astype(np.float32)
        flags = np.concatenate(p["flags"]).astype(np.uint8)
        idx = np.concatenate(p["idx"]).astype(np.int64)
        assert len(pos) < 65535, f"too many vertices for u16 indices: {len(pos)}"
        if not k.startswith("wheel"):
            min_y = min(min_y, float(pos[:, 1].min()))
        else:
            min_y = min(min_y, float((pos[:, 1] + p["pivot"][1]).min()))
        out_parts.append({"pos": pos, "nrm": nrm, "uv": uv, "col": col, "mr": mat, "flags": flags, "idx": idx, "pivot": p["pivot"].copy()})

    # shift so the lowest point rests on y = 0
    shift = np.array([0.0, -min_y, 0.0], dtype=np.float32)
    if abs(min_y) > 1e-4:
        for k, pt in zip(PARTS, out_parts):
            if k.startswith("wheel"):
                pt["pivot"] = pt["pivot"] + shift
            else:
                pt["pos"] = pt["pos"] + shift[None, :]
    return j, blob, base_img, nrm_img, mr_img, out_parts


def quantize_part(pt):
    pos, nrm, uv, col, mat, flags, idx, pivot = (
        pt["pos"], pt["nrm"], pt["uv"], pt["col"], pt["mr"], pt["flags"], pt["idx"], pt["pivot"],
    )
    center = (pos.min(axis=0) + pos.max(axis=0)) * 0.5
    half = np.maximum((pos.max(axis=0) - pos.min(axis=0)) * 0.5, 1e-5)
    qpos = np.round((pos - center[None, :]) / half[None, :] * 32767.0).clip(-32768, 32767).astype(np.int16)
    ln = np.linalg.norm(nrm, axis=1, keepdims=True)
    nrm = nrm / np.maximum(ln, 1e-6)
    qn = np.round(nrm * 127.0).clip(-127, 127).astype(np.int8)
    quv = np.round(np.clip(uv, 0.0, 1.0) * 65535.0).astype(np.uint16)
    qc = np.round(np.clip(col, 0.0, 1.0) * 255.0).astype(np.uint8)
    qm = np.round(np.clip(mat, 0.0, 1.0) * 255.0).astype(np.uint8)
    return center, half, qpos, qn, quv, qc, qm, flags, idx, pivot


def build_vcar(parts):
    q = [quantize_part(p) for p in parts]
    out = bytearray()
    out += b"VCAR" + struct.pack("<II", 2, len(parts))
    for center, half, qpos, qn, quv, qc, qm, flags, idx, pivot in q:
        assert len(idx) % 3 == 0 and idx.max() < len(qpos)
        out += struct.pack("<3f3f3fII", *center, *half, *pivot, len(qpos), len(idx))
    for center, half, qpos, qn, quv, qc, qm, flags, idx, pivot in q:
        for i in range(len(qpos)):
            out += struct.pack(
                "<hhhBBbbbBHHBBBB",
                int(qpos[i, 0]), int(qpos[i, 1]), int(qpos[i, 2]),
                int(qm[i, 0]), int(qm[i, 1]),
                int(qn[i, 0]), int(qn[i, 1]), int(qn[i, 2]), int(flags[i]),
                int(quv[i, 0]), int(quv[i, 1]),
                int(qc[i, 0]), int(qc[i, 1]), int(qc[i, 2]), int(qc[i, 3]),
            )
        out += idx.astype("<u2").tobytes()
    return bytes(out)


def build_textures(j, blob, base_img, nrm_img, mr_img, base_path, detail_path):
    im = Image.open(io.BytesIO(image_bytes(j, blob, base_img))).convert("RGB")
    im = im.resize((TEX_SIZE, TEX_SIZE), Image.Resampling.LANCZOS)
    im.save(base_path, "WEBP", quality=86, method=4)
    if nrm_img is None and mr_img is None:
        return False
    if nrm_img is not None:
        nr = np.asarray(Image.open(io.BytesIO(image_bytes(j, blob, nrm_img))).convert("RGB").resize((TEX_SIZE, TEX_SIZE), Image.Resampling.LANCZOS), dtype=np.uint8)
    else:
        nr = np.full((TEX_SIZE, TEX_SIZE, 3), 128, dtype=np.uint8)
    if mr_img is not None:
        mr = np.asarray(Image.open(io.BytesIO(image_bytes(j, blob, mr_img))).convert("RGB").resize((TEX_SIZE, TEX_SIZE), Image.Resampling.LANCZOS), dtype=np.uint8)
    else:
        mr = np.zeros((TEX_SIZE, TEX_SIZE, 3), dtype=np.uint8)
        mr[..., 1] = 255
    det = np.zeros((TEX_SIZE, TEX_SIZE * 2, 3), dtype=np.uint8)
    det[:, :TEX_SIZE, 0] = nr[..., 0]
    det[:, :TEX_SIZE, 1] = nr[..., 1]
    det[:, :TEX_SIZE, 2] = mr[..., 1]
    det[:, TEX_SIZE:, 0] = mr[..., 2]
    Image.fromarray(det, "RGB").save(detail_path, "WEBP", quality=82, method=4)
    return True


def main():
    cat = json.load(open(CATALOG, encoding="utf-8"))
    os.makedirs(OUT, exist_ok=True)
    manifest = {"bases": []}
    key = 0
    total_vcar = total_img = 0
    for base in cat["bases"]:
        bdir = os.path.join(OUT, base["id"])
        os.makedirs(bdir, exist_ok=True)
        mb = {"id": base["id"], "name": base["name"], "tagline": base["tagline"], "accent": base["accent"], "cars": []}
        for car in base["cars"]:
            src = os.path.join(SRC, car["slug"] + ".glb")
            j, blob, base_img, nrm_img, mr_img, parts = load_car(src)
            tris = sum(len(p["idx"]) // 3 for p in parts)
            vcar = build_vcar(parts)
            vname = f"{base['id']}/{car['id']}.vcar"
            tname = f"{base['id']}/{car['id']}.webp"
            dname = f"{base['id']}/{car['id']}_d.webp"
            open(os.path.join(OUT, vname), "wb").write(vcar)
            has_detail = build_textures(j, blob, base_img, nrm_img, mr_img, os.path.join(OUT, tname), os.path.join(OUT, dname))
            # dimensions (model space)
            wpos = [p["pos"] + (p["pivot"][None, :] if PARTS[i].startswith("wheel") else 0.0) for i, p in enumerate(parts)]
            xs = np.concatenate([w[:, 0] for w in wpos])
            ys = np.concatenate([w[:, 1] for w in wpos])
            zs = np.concatenate([w[:, 2] for w in wpos])
            ts = os.path.getsize(os.path.join(OUT, tname))
            ds = os.path.getsize(os.path.join(OUT, dname)) if has_detail else 0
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
                    "detail": dname if has_detail else None,
                    "tris": tris,
                    "size": [round(float(zs.max() - zs.min()), 2), round(float(ys.max() - ys.min()), 2), round(float(xs.max() - xs.min()), 2)],
                    "source": f"https://grab3d.com/models/vehicles/{car['slug']}/",
                    "author": "Grab3D",
                    "license": "CC0-1.0",
                }
            )
            total_vcar += len(vcar)
            total_img += ts + ds
            print(f"{key:2d} {base['id']}/{car['id']:6s} tris={tris:5d} vcar={len(vcar)/1024:6.0f}KB base={ts/1024:4.0f}KB detail={ds/1024:4.0f}KB size={mb['cars'][-1]['size']}", flush=True)
            key += 1
            del j, blob, parts, vcar
            gc.collect()
        manifest["bases"].append(mb)
    mpath = os.path.join(OUT, "manifest.json")
    json.dump(manifest, open(mpath, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"cars={key} vcar_total={total_vcar/1024/1024:.1f}MB img_total={total_img/1024/1024:.1f}MB manifest={mpath}")


if __name__ == "__main__":
    main()
