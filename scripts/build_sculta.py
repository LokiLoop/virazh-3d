#!/usr/bin/env python3
"""Builds Sculta-authored prop models into web/public/assets/sculta/props.bin.

Input:  sculta/*.sculta (Sculta-Pipe sources, Z-up, metres)
Tool:   Sculta CLI (SCULTA_BIN or `sculta` in PATH); run as
        `sculta eval --strict --profile visual --scene --out <name>.glb <src>`
Output: web/public/assets/sculta/props.bin (.vprop pack, version 2, quantized)
        web/public/assets/sculta/props.json (names, vertex/triangle counts, bounds)

.vprop layout (little endian):
  magic "VPRP", u32 version=2, u32 count
  per model: u16 name_len, name utf8, u32 n_verts, u32 n_idx,
             f32 min[3], f32 size[3], n_verts * 16-byte vertex, n_idx * u16
Vertex (16 bytes): pos u16x3 normal i8x3 color u8x4 uv u8x2 kind i8
  pos = min + q/65535 * size; normal = q/127; color = q/255; uv = q/255
  uv = [metallic, roughness]
  color.rgb = linear albedo (glass: tint; emissive: emitted radiance); color.a < 0.5 => tintable
  kind: -9 PBR prop, -10 glass, -11 emissive

Sculta GLB is already glTF Y-up metres: game coords = GLB coords.
"""
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "sculta")
OUT_DIR = os.path.join(ROOT, "web", "public", "assets", "sculta")
BUILD = os.environ.get("SCULTA_BUILD_DIR", os.path.join(tempfile.gettempdir(), "virazh-sculta"))
MODELS = ["crane", "gantry", "lighthouse", "turbine", "tower", "warehouse", "cabin"]

KIND_PROP = -9.0
KIND_GLASS = -10.0
KIND_EMIT = -11.0

CTYPE = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}


def find_sculta():
    cand = [os.environ.get("SCULTA_BIN"), shutil.which("sculta"), "/tmp/opencode/sculta/target/release/sculta"]
    for c in cand:
        if c and os.path.exists(c):
            return c
    sys.exit("sculta CLI not found: set SCULTA_BIN")


def run_sculta(bin_path, name, glb_path):
    src = os.path.join(SRC, name + ".sculta")
    cmd = [bin_path, "eval", "--strict", "--profile", "visual", "--scene", "--out", glb_path, src]
    r = subprocess.run(cmd, capture_output=True, text=True)
    out = (r.stdout or "") + (r.stderr or "")
    if r.returncode != 0 or "ERR:" in out or not out.lstrip().startswith("OK"):
        sys.exit(f"sculta failed for {name}:\n{out[-2000:]}")
    first = out.strip().splitlines()[0]
    return first


def parse_glb(path):
    data = open(path, "rb").read()
    magic, ver, _total = struct.unpack_from("<4sII", data, 0)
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


def quat_mat(q):
    x, y, z, w = q
    return np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ],
        dtype=np.float64,
    )


def node_mat(n):
    m = np.eye(4)
    if "matrix" in n:
        m = np.array(n["matrix"], dtype=np.float64).reshape(4, 4).T
        return m
    t = np.array(n.get("translation", [0.0, 0.0, 0.0]), dtype=np.float64)
    r = quat_mat(n.get("rotation", [0.0, 0.0, 0.0, 1.0]))
    s = np.array(n.get("scale", [1.0, 1.0, 1.0]), dtype=np.float64)
    m[:3, :3] = r * s[None, :]
    m[:3, 3] = t
    return m


def material_info(j, mat):
    pbr = mat.get("pbrMetallicRoughness", {})
    name = mat.get("name", "")
    base = np.array(pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0]), dtype=np.float64)[:3]
    metal = float(pbr.get("metallicFactor", 1.0))
    rough = float(pbr.get("roughnessFactor", 1.0))
    ext = mat.get("extensions", {})
    emis = mat.get("emissiveFactor")
    strength = float(ext.get("KHR_materials_emissive_strength", {}).get("emissiveStrength", 1.0))
    transmission = float(ext.get("KHR_materials_transmission", {}).get("transmissionFactor", 0.0))
    is_tint = "tint" in name
    is_glass = transmission > 0.0 or "glass" in name.lower()
    is_emit = emis is not None and max(emis) > 0.01
    if is_glass:
        kind = KIND_GLASS
        color = np.array([base[0], base[1], base[2], 1.0])
    elif is_emit:
        kind = KIND_EMIT
        e = np.array(emis, dtype=np.float64) * max(strength, 1.0)
        color = np.array([e[0], e[1], e[2], 1.0])
    else:
        kind = KIND_PROP
        color = np.array([base[0], base[1], base[2], 0.0 if is_tint else 1.0])
    return name, kind, color, metal, rough


def load_model(path):
    j, blob = parse_glb(path)
    verts = []
    idx = []
    nverts = 0
    nodes = j["nodes"]
    scene = j["scenes"][j.get("scene", 0)]
    order2 = []

    def walk(ni, parent):
        n = nodes[ni]
        wm = parent @ node_mat(n)
        if "mesh" in n:
            order2.append((ni, wm))
        for c in n.get("children", []):
            walk(c, wm)

    for r in scene.get("nodes", []):
        walk(r, np.eye(4))

    mats_cache = {}

    def minfo(mi):
        if mi not in mats_cache:
            mats_cache[mi] = material_info(j, j["materials"][mi])
        return mats_cache[mi]

    parts_info = []
    for ni, wm in order2:
        n = nodes[ni]
        mesh = j["meshes"][n["mesh"]]
        nm = wm[:3, :3]
        nmat = np.linalg.inv(nm).T if abs(np.linalg.det(nm)) > 1e-12 else nm
        for pr in mesh["primitives"]:
            pos = accessor(j, blob, pr["attributes"]["POSITION"]).astype(np.float64).reshape(-1, 3)
            nrm = accessor(j, blob, pr["attributes"]["NORMAL"]).astype(np.float64).reshape(-1, 3)
            p = pos @ nm.T + wm[:3, 3]
            nn = nrm @ nmat.T
            ln = np.linalg.norm(nn, axis=1, keepdims=True)
            nn = nn / np.maximum(ln, 1e-9)
            # Sculta exports glTF Y-up already: (sx, sz, -sy), metres.
            p_game = p
            n_game = nn
            tri = accessor(j, blob, pr["indices"]).astype(np.int64).reshape(-1) if "indices" in pr else np.arange(len(p), dtype=np.int64)
            mname, kind, color, metal, rough = minfo(pr["material"])
            col = np.tile(color[None, :], (len(p), 1))
            uv = np.tile(np.array([[metal, rough]], dtype=np.float64), (len(p), 1))
            verts.append(np.concatenate([p_game, n_game, col, uv, np.full((len(p), 1), kind)], axis=1).astype("<f4"))
            idx.append(tri + nverts)
            nverts += len(p)
            parts_info.append((n.get("name", ""), mname, len(p), len(tri) // 3))
    v = np.concatenate(verts, axis=0)
    i = np.concatenate(idx, axis=0).astype("<u4")
    return v, i, parts_info


def main():
    bin_path = find_sculta()
    os.makedirs(BUILD, exist_ok=True)
    os.makedirs(OUT_DIR, exist_ok=True)
    chunks = []
    meta = []
    total_v = total_t = 0
    for name in MODELS:
        glb = os.path.join(BUILD, name + ".glb")
        first = run_sculta(bin_path, name, glb)
        v, i, parts = load_model(glb)
        nv, ni = len(v), len(i)
        assert 0 < nv < 65536 and 0 < ni < 2**31
        pos = v[:, 0:3].astype(np.float64)
        bmin = pos.min(axis=0)
        bmax = pos.max(axis=0)
        size = np.maximum(bmax - bmin, 1e-6)
        pq = np.clip(np.rint((pos - bmin) / size * 65535.0), 0, 65535).astype("<u2")
        nq = np.clip(np.rint(v[:, 3:6].astype(np.float64) * 127.0), -127, 127).astype("i1")
        cq = np.clip(np.rint(v[:, 6:10].astype(np.float64) * 255.0), 0, 255).astype("u1")
        uq = np.clip(np.rint(v[:, 10:12].astype(np.float64) * 255.0), 0, 255).astype("u1")
        kq = np.clip(np.rint(v[:, 12].astype(np.float64)), -128, 127).astype("i1")
        packed = np.concatenate(
            [pq.view("u1").reshape(nv, 6), nq.view("u1").reshape(nv, 3), cq, uq, kq.view("u1").reshape(nv, 1)], axis=1
        ).astype("u1").tobytes()
        iq = i.astype("<u2")
        assert int(i.max()) < nv
        nb = name.encode("utf-8")
        chunk = (
            struct.pack("<H", len(nb)) + nb + struct.pack("<II", nv, ni)
            + struct.pack("<6f", *bmin.tolist(), *size.tolist()) + packed + iq.tobytes()
        )
        chunks.append(chunk)
        total_v += nv
        total_t += ni // 3
        meta.append({"name": name, "verts": nv, "tris": ni // 3, "min": [round(x, 3) for x in bmin], "max": [round(x, 3) for x in bmax]})
        print(f"{name:10s} {first.strip():24s} verts={nv:6d} tris={ni // 3:6d} bbox=[{bmin[0]:.1f},{bmin[1]:.1f},{bmin[2]:.1f}]..[{bmax[0]:.1f},{bmax[1]:.1f},{bmax[2]:.1f}]")
    pack = b"VPRP" + struct.pack("<II", 2, len(chunks)) + b"".join(chunks)
    out_bin = os.path.join(OUT_DIR, "props.bin")
    with open(out_bin, "wb") as f:
        f.write(pack)
    with open(os.path.join(OUT_DIR, "props.json"), "w") as f:
        json.dump({"version": 2, "models": meta}, f, indent=1)
    print(f"props.bin: {len(pack)} bytes, {len(chunks)} models, {total_v} verts, {total_t} tris")


if __name__ == "__main__":
    main()
