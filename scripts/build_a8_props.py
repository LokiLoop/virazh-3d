#!/usr/bin/env python3
"""Extracts Asphalt 8 (Gameloft) environment models from the demo OBB into vprop packs.

Input:  OBB (A8_OBB env or default path) — models/<name>.pig + textures_android/*.tga
Output: web/public/assets/a8/a8_props.bin + a8_props.json (new A8-only pack)
        web/public/assets/sculta/props.bin + props.json (Sculta base models + A8 models merged)
        (the runtime only fetches assets/sculta/props.bin, so A8 models must live there too)

PIG geometry is parsed with the same parser as scripts/build_a8_cars.py (LZ4 geo,
Z-up -> Y-up: x, z, -y). Vertex colour is sampled from each material's DF texture at
the vertex UV (sRGB -> linear), so the models keep their painted facades/statues
without any texture atlas. Emissive "glow" materials get kind -11 (warm radiance).
Licensing: A8 demo assets, same status as the A8 cars/audio already shipped
(see CREDITS.md — Gameloft demo, non-commercial fan project).
"""
import json
import os
import struct
import sys
import zipfile

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_a8_cars import OBB, decode_kty, node_matrices, parse_pig  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_A8 = os.path.join(ROOT, "web", "public", "assets", "a8")
OUT_SCULTA = os.path.join(ROOT, "web", "public", "assets", "sculta")

KIND_PROP = -9.0
KIND_EMIT = -11.0

# Stylised colour ramps for tower facades: the DF atlases are authored for a night
# scene (near-black glass) and their vertex UVs mostly land on dark texels. Map the
# sampled luminance onto a daylit dark->light ramp instead of using raw texels.
RAMPS = {
    "a8_skytree": ((0.46, 0.53, 0.63), (0.86, 0.89, 0.94), 4.5),
    "a8_tokyotower": ((0.80, 0.25, 0.10), (0.96, 0.62, 0.40), 4.0),
    "a8_cocoon": ((0.12, 0.20, 0.25), (0.48, 0.66, 0.72), 4.5),
    "a8_goverment": ((0.15, 0.20, 0.25), (0.72, 0.75, 0.72), 4.5),
    "a8_roppongi": ((0.10, 0.23, 0.27), (0.58, 0.75, 0.76), 3.6),
    "a8_shinjuku": ((0.16, 0.22, 0.31), (0.68, 0.74, 0.82), 4.5),
    "a8_fountain": ((0.50, 0.46, 0.38), (0.86, 0.80, 0.66), 1.4),
}

# out_name -> (pig model, df texture)
# Models are kept at native scale; mesh.rs scales to the target height it needs.
MODELS = [
    ("a8_skytree", "tok_tier3_building_skytree", "tok_tier3_buidling_cocoontree.tga"),
    ("a8_tokyotower", "tok_tier3_building_tokyotower", "tok_tier3_buidling_tokyotower_df.tga"),
    ("a8_cocoon", "tok_tier3_building_cocoon", "tok_tier3_buidling_cocoontree.tga"),
    ("a8_goverment", "tok_tier3_building_goverment", "tok_tier3_buidling_government.tga"),
    ("a8_roppongi", "tok_tier3_building_roppongihills", "tok_tier3_building_roppongihills_df.tga"),
    ("a8_shinjuku", "tok_tier3_building_shinjukuparktower", "tok_tier3_buildings_shinjukuparktower_df.tga"),
    ("a8_buddha", "chn_landmark_bigstatue_a", "chn_prop_statuea_df.tga"),
    ("a8_bodhisattva", "chn_landmark_bigstatue_b", "chn_prop_statueb_df.tga"),
    ("a8_fountain", "dub_fountain", "fx_waterfountainmask.tga"),
    ("a8_mailbox", "lnd_prop_break_mailbox", "lnd_mailbox_df.tga"),
    ("a8_streetlight", "lnd_prop_break_streetlight", "lnd_streetlight_df.tga"),
    ("a8_subway", "tok_propbreak_subway", "tok_prop_break_subway_df.tga"),
    ("a8_lifeguard", "bar_prop_lifeguardchair", "bar_prop_lifeguardchair_df.tga"),
    ("a8_bamboo", "tok_prop_bamboofence", "tok_prop_break_bamboofence_df.tga"),
]


def srgb_to_linear(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


class TexCache:
    def __init__(self, z):
        self.z = z
        self.names = {n.split("/")[-1].lower(): n for n in z.namelist() if n.startswith("textures_android/")}
        self.cache = {}

    def sample(self, tex_name, uv):
        key = tex_name.lower()
        path = self.names.get(key)
        if path is None:
            for n, p in self.names.items():
                if n.startswith(key.replace(".tga", "")):
                    path = p
                    break
        if path is None:
            return None
        if path not in self.cache:
            try:
                self.cache[path] = np.asarray(decode_kty(self.z.read(path)), dtype=np.float32) / 255.0
            except Exception:
                self.cache[path] = None
        img = self.cache[path]
        if img is None:
            return None
        h, w, _ = img.shape
        u = np.mod(uv[:, 0], 1.0)
        v = np.mod(uv[:, 1], 1.0)
        x = np.clip((u * (w - 1)).round().astype(int), 0, w - 1)
        y = np.clip(((1.0 - v) * (h - 1)).round().astype(int), 0, h - 1)
        # 3x3 box to avoid single-texel noise (windows/glows)
        acc = np.zeros((len(uv), 3), dtype=np.float32)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                acc += img[np.clip(y + dy, 0, h - 1), np.clip(x + dx, 0, w - 1)]
        return acc / 9.0


def is_glow(mat):
    m = mat.lower()
    return "glow" in m or "emissive" in m or "fx_" in m


def load_pig_model(z, tex: TexCache, out_name, pig_name, df_tex, ramps=RAMPS):
    nodes, objects, mat_diff = parse_pig(z.read(f"models/{pig_name}.pig"))
    mats = node_matrices(nodes)
    pos_all, nrm_all, uv_all, col_all, kind_all, idx_all = [], [], [], [], [], []
    off = 0
    for o in objects:
        M = mats[o["node_id"]]
        if not o["meshes"]:
            continue
        first_lod = min(m["lod"] for m in o["meshes"])
        for m in o["meshes"]:
            if m["lod"] != first_lod:
                continue
            mat = m["mat"]
            if mat.lower().endswith("_refl") or "reflection" in mat.lower():
                continue  # flat mirror helper quad, not visible geometry
            if "alpha" in mat_diff.get(mat.lower(), "").lower():
                continue  # alpha cards (glow quads, decals)
            v = m["v"].astype(np.float64)
            if len(v) == 0:
                continue
            if m["pos"] is not None and m["scale"] is not None:
                v = v * np.array(m["scale"])[None, :] + np.array(m["pos"])[None, :]
            v = v @ M[:3, :3].T + M[:3, 3]
            # PIG is Z-up -> Y-up
            p = np.stack([v[:, 0], v[:, 2], -v[:, 1]], axis=1)
            if m["n"] is not None and len(m["n"]) == len(v):
                n = m["n"].astype(np.float64) @ np.linalg.inv(M[:3, :3])
                n = np.stack([n[:, 0], n[:, 2], -n[:, 1]], axis=1)
                ln = np.linalg.norm(n, axis=1, keepdims=True)
                n = n / np.maximum(ln, 1e-9)
            else:
                n = np.zeros_like(p)
            uv = m["uv"].astype(np.float64) if m["uv"] is not None and len(m["uv"]) == len(v) else np.zeros((len(v), 2))
            tris = m["i"].reshape(-1, 3)
            glow = is_glow(mat)
            if glow:
                # warm window/neon light speed: emissive radiance from the glow map
                tex_name = mat_diff.get(mat.lower(), "fx_glows01.tga")
                s = tex.sample(tex_name, uv)
                if s is None:
                    s = np.ones((len(v), 3))
                lum = np.clip(s.max(axis=1), 0.0, 1.0)
                k = 0.38 + 0.62 * lum
                col = np.stack([k * 1.0, k * 0.84, k * 0.58], axis=1)
                kind = np.full(len(v), KIND_EMIT)
            else:
                tex_name = mat_diff.get(mat.lower(), df_tex)
                s = tex.sample(tex_name, uv)
                if s is None:
                    s = tex.sample(df_tex, uv)
                if s is None:
                    s = np.tile(np.array([[0.55, 0.55, 0.55]], dtype=np.float64), (len(v), 1))
                if ramps and out_name in ramps and s is not None:
                    dark, light, gain = ramps[out_name]
                    lum = s[:, 0] * 0.2126 + s[:, 1] * 0.7152 + s[:, 2] * 0.0722
                    k = np.clip(lum * gain, 0.0, 1.0) * 0.85
                    srgb = np.array(dark)[None, :] * (1.0 - k[:, None]) + np.array(light)[None, :] * k[:, None]
                    col = srgb_to_linear(srgb)
                else:
                    col = srgb_to_linear(s)
                kind = np.full(len(v), KIND_PROP)
            pos_all.append(p)
            nrm_all.append(n)
            uv_all.append(uv)
            col_all.append(col)
            kind_all.append(kind)
            idx_all.append(tris.astype(np.int64) + off)
            off += len(p)
    if not pos_all:
        raise SystemExit(f"{pig_name}: no renderable geometry")
    p = np.concatenate(pos_all)
    n = np.concatenate(nrm_all)
    uv = np.concatenate(uv_all)
    col = np.concatenate(col_all)
    kind = np.concatenate(kind_all)
    tris = np.concatenate(idx_all)
    # centre on XZ, floor at Y=0
    pmin = p.min(axis=0)
    pmax = p.max(axis=0)
    cx, cz = (pmin[0] + pmax[0]) * 0.5, (pmin[2] + pmax[2]) * 0.5
    p = p - np.array([cx, pmin[1], cz])
    # fix missing normals from face normals
    bad = np.linalg.norm(n, axis=1) < 0.5
    if bad.any():
        fn = np.cross(p[tris[:, 1]] - p[tris[:, 0]], p[tris[:, 2]] - p[tris[:, 0]])
        acc = np.zeros_like(p)
        for k in range(3):
            np.add.at(acc, tris[:, k], fn)
        ln = np.linalg.norm(acc, axis=1, keepdims=True)
        acc = acc / np.maximum(ln, 1e-9)
        n = np.where(bad[:, None] | (ln < 1e-6), acc, n)
        # vertices that got no face normal keep up
        still = np.linalg.norm(n, axis=1) < 0.5
        n[still] = (0.0, 1.0, 0.0)
    # pack PBR metal/rough into uv (vprop uv = [metallic, roughness])
    uv_pbr = np.tile(np.array([[0.28, 0.42]], dtype=np.float64), (len(p), 1))
    uv_pbr[kind == KIND_EMIT] = (0.0, 0.6)
    return p, n, col, uv_pbr, kind, tris


def quantize_chunk(name, p, n, col, uv, kind, tris):
    nv = len(p)
    ws = np.concatenate([p, n, np.clip(col, 0.0, 1.0), uv, kind[:, None]], axis=1).astype(np.float64)
    bmin = p.min(axis=0)
    bmax = p.max(axis=0)
    size = np.maximum(bmax - bmin, 1e-6)
    pq = np.clip(np.rint((p - bmin) / size * 65535.0), 0, 65535).astype("<u2")
    nq = np.clip(np.rint(n * 127.0), -127, 127).astype("i1")
    cq3 = np.clip(np.rint(col * 255.0), 0, 255).astype("u1")
    cq = np.concatenate([cq3, np.full((nv, 1), 255, dtype="u1")], axis=1)
    uq = np.clip(np.rint(uv * 255.0), 0, 255).astype("u1")
    kq = np.clip(np.rint(kind.reshape(-1, 1)), -127, 127).astype("i1")
    packed = np.concatenate(
        [pq.view("u1").reshape(nv, 6), nq.view("u1").reshape(nv, 3), cq, uq, kq.view("u1").reshape(nv, 1)], axis=1
    ).astype("u1")
    assert packed.shape[1] == 16, packed.shape.tobytes()
    iq = tris.reshape(-1).astype("<u2")
    nb = name.encode("utf-8")
    chunk = (
        struct.pack("<H", len(nb)) + nb + struct.pack("<II", nv, len(iq))
        + struct.pack("<6f", *bmin.tolist(), *size.tolist()) + packed.tobytes() + iq.tobytes()
    )
    assert nv < 65536 and len(iq) < 2**31
    meta = {
        "name": name,
        "verts": int(nv),
        "tris": int(len(iq) // 3),
        "min": [round(float(x), 3) for x in bmin],
        "max": [round(float(x), 3) for x in bmax],
    }
    return chunk, meta, ws


def read_pack(path):
    """Returns list of (name, raw_chunk_bytes, meta) from an existing vprop pack."""
    data = open(path, "rb").read()
    assert data[:4] == b"VPRP"
    ver, count = struct.unpack_from("<II", data, 4)
    assert ver == 2
    off = 12
    out = []
    for _ in range(count):
        start = off
        try:
            nlen = struct.unpack_from("<H", data, off)[0]
            if nlen == 0 or nlen > 64:
                break
            name = data[off + 2 : off + 2 + nlen].decode("utf-8")
            p = off + 2 + nlen
            nv, ni = struct.unpack_from("<II", data, p)
            bmin = struct.unpack_from("<3f", data, p + 8)
            size = struct.unpack_from("<3f", data, p + 20)
            end = p + 32 + nv * 16 + ni * 2
            if end > len(data):
                break
        except (struct.error, UnicodeDecodeError):
            break
        off = end
        out.append((name, data[start:off], {"name": name, "verts": nv, "tris": ni // 3,
                                              "min": [round(x, 3) for x in bmin],
                                              "max": [round(bmin[k] + size[k], 3) for k in range(3)]}))
    return out


def write_pack(path, chunks):
    pack = b"VPRP" + struct.pack("<II", 2, len(chunks)) + b"".join(chunks)
    with open(path, "wb") as f:
        f.write(pack)


def main():
    os.makedirs(OUT_A8, exist_ok=True)
    z = zipfile.ZipFile(os.environ.get("A8_OBB", OBB))
    tex = TexCache(z)
    a8_chunks, a8_meta = [], []
    for out_name, pig_name, df_tex in MODELS:
        p, n, col, uv, kind, tris = load_pig_model(z, tex, out_name, pig_name, df_tex)
        chunk, meta, _ = quantize_chunk(out_name, p, n, col, uv, kind, tris)
        a8_chunks.append(chunk)
        a8_meta.append(meta)
        h = meta["max"][1] - meta["min"][1]
        print(f"{out_name:14s} <- {pig_name:34s} v={meta['verts']:5d} t={meta['tris']:5d} h={h:7.1f}m")
    write_pack(os.path.join(OUT_A8, "a8_props.bin"), a8_chunks)
    with open(os.path.join(OUT_A8, "a8_props.json"), "w") as f:
        json.dump({"version": 2, "source": "Asphalt 8 demo OBB (Gameloft)", "models": a8_meta}, f, indent=1)

    # Merge into the runtime pack: keep the Sculta-authored base models, replace a8_* entries.
    sculta_bin = os.path.join(OUT_SCULTA, "props.bin")
    sculta_json = os.path.join(OUT_SCULTA, "props.json")
    base_meta = json.load(open(sculta_json))["models"] if os.path.exists(sculta_json) else []
    if os.path.exists(sculta_bin):
        existing = read_pack(sculta_bin)
        base_chunks = [c for n, c, _ in existing if not n.startswith("a8_")]
        by_name = {m["name"]: m for m in base_meta}
        base_meta = [by_name.get(n, {"name": n}) for n, _, _ in existing if not n.startswith("a8_")]
    else:
        base_chunks = []
    merged_chunks = base_chunks + a8_chunks
    merged_meta = base_meta + a8_meta
    write_pack(sculta_bin, merged_chunks)
    with open(sculta_json, "w") as f:
        json.dump({"version": 2, "models": merged_meta}, f, indent=1)
    tb = os.path.getsize(sculta_bin)
    tv = sum(m.get("verts", 0) for m in merged_meta)
    tt = sum(m.get("tris", 0) for m in merged_meta)
    print(f"a8_props.bin: {os.path.getsize(os.path.join(OUT_A8, 'a8_props.bin'))} bytes, {len(a8_chunks)} models")
    print(f"sculta/props.bin: {tb} bytes, {len(merged_chunks)} models, {tv} verts, {tt} tris")


if __name__ == "__main__":
    main()
