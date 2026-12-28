#!/usr/bin/env python3
"""Builds Asphalt 8 (Gameloft) cars from the user-provided OBB into .vcar assets.

Input:  OBB path (A8_OBB env or first CLI arg), models/car_<slug>_low.pig + textures_android/*.tga
Output: web/public/assets/cars/<base>/<id>.{vcar,webp,_d.webp} + manifest entries

Textures are KTY11 containers (ETC1 blocks + extended HQ blocks) — decoded by the
minimal decoder below (HQ blocks are skipped in favor of their ETC1 fallback).
Car meshes come from Gameloft PIG files (LZ4 geometry, quantized i16 or f32 attrs).
"""
import json
import os
import re
import struct
import sys
import zipfile

import numpy as np
from PIL import Image

from build_cars import OUT, PARTS, build_vcar, pack_flags, quantize_part

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OBB = os.environ.get(
    "A8_OBB",
    "/home/andrey/a8tmp/gameloft/games/GloftA8HP/main.sa2.Asphalt8.obb",
)

# ---------- KTY11 / ETC1 decoder ----------
_COMP = (0, 8, 16, 24, -32, -24, -16, -8)
_MOD = (
    (2, 8, -2, -8),
    (5, 17, -5, -17),
    (9, 29, -9, -29),
    (13, 42, -13, -42),
    (18, 60, -18, -60),
    (24, 80, -24, -80),
    (33, 106, -33, -106),
    (47, 183, -47, -183),
)


def _valid_etc1(u):
    if not (u[3] & 2):
        return True
    for c in range(3):
        v = (u[c] & 0xF8) + _COMP[u[c] & 7]
        if v < 0 or v > 248:
            return False
    return True


def _decode_block(u, out, w, bx, by, h):
    diff = u[3] & 2
    flip = u[3] & 1
    t1 = (u[3] >> 5) & 7
    t2 = (u[3] >> 2) & 7
    if diff:
        r1 = (u[0] & 0xF8) | ((u[0] & 0xF8) >> 5)
        g1 = (u[1] & 0xF8) | ((u[1] & 0xF8) >> 5)
        b1 = (u[2] & 0xF8) | ((u[2] & 0xF8) >> 5)
        r2 = (u[0] & 0xF8) + _COMP[u[0] & 7]
        g2 = (u[1] & 0xF8) + _COMP[u[1] & 7]
        b2 = (u[2] & 0xF8) + _COMP[u[2] & 7]
        r2 = (r2 | (r2 >> 5)) if 0 <= r2 <= 255 else max(0, min(255, r2))
        g2 = (g2 | (g2 >> 5)) if 0 <= g2 <= 255 else max(0, min(255, g2))
        b2 = (b2 | (b2 >> 5)) if 0 <= b2 <= 255 else max(0, min(255, b2))
    else:
        r1 = (u[0] & 0xF0) | (u[0] >> 4)
        g1 = (u[1] & 0xF0) | (u[1] >> 4)
        b1 = (u[2] & 0xF0) | (u[2] >> 4)
        r2 = (u[0] & 15) * 17
        g2 = (u[1] & 15) * 17
        b2 = (u[2] & 15) * 17
    pw = (u[4] << 24) | (u[5] << 16) | (u[6] << 8) | u[7]
    for i in range(16):
        x = i & 3
        y = i >> 2
        pi = ((pw >> i) & 1) | (((pw >> (16 + i)) & 1) << 1)
        sub = (0 if y < 2 else 1) if not flip else (0 if x < 2 else 1)
        r, g, b, t = (r1, g1, b1, t1) if sub == 0 else (r2, g2, b2, t2)
        m = _MOD[t][pi]
        px = bx + x
        py = by + y
        if px < w and py < h:
            o = (py * w + px) * 3
            out[o] = max(0, min(255, r + m))
            out[o + 1] = max(0, min(255, g + m))
            out[o + 2] = max(0, min(255, b + m))


def decode_kty(data):
    """Decode a KTY11 container (custom ETC1 wrapper) -> PIL RGB image."""
    hdr = struct.unpack_from("<13I", data, 12)
    w, h, mips = hdr[6], hdr[7], hdr[11]
    off = 64
    level = None
    for m in range(mips):
        sz = struct.unpack_from("<I", data, off)[0]
        off += 4
        if m == 0:
            level = data[off : off + sz]
        off += sz
    out = bytearray(w * h * 3)
    i = 0
    for by in range((h + 3) // 4):
        for bx in range((w + 3) // 4):
            u = level[i : i + 8]
            if not _valid_etc1(u):
                u = level[i + 8 : i + 16]
                i += 16
            else:
                i += 8
            _decode_block(u, out, w, bx * 4, by * 4, h)
    return Image.frombytes("RGB", (w, h), bytes(out))


# ---------- PIG model parser ----------
def _u16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def _i16(b, o):
    return struct.unpack_from("<h", b, o)[0]


def _u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def _i32(b, o):
    return struct.unpack_from("<i", b, o)[0]


def _f32(b, o):
    return struct.unpack_from("<f", b, o)[0]


def _read_str(b, o):
    n = _u16(b, o)
    return o + 2 + n, b[o + 2 : o + 2 + n].decode("utf-8", errors="replace")


def _lz4(src, dst_size):
    out = bytearray(dst_size)
    n = pos = 0
    end = len(src)
    while pos < end:
        tok = src[pos]
        pos += 1
        lit = tok >> 4
        if lit == 15:
            while True:
                b = src[pos]
                pos += 1
                lit += b
                if b != 255:
                    break
        if n + lit > len(out):
            out.extend(b"\x00" * (n + lit - len(out)))
        out[n : n + lit] = src[pos : pos + lit]
        pos += lit
        n += lit
        if pos >= end:
            break
        off = src[pos] | (src[pos + 1] << 8)
        pos += 2
        mlen = (tok & 15) + 4
        if (tok & 15) == 15:
            while True:
                b = src[pos]
                pos += 1
                mlen += b
                if b != 255:
                    break
        if n + mlen > len(out):
            out.extend(b"\x00" * (n + mlen - len(out)))
        for k in range(mlen):
            out[n + k] = out[n + k - off]
        n += mlen
    return bytes(out[:dst_size])


def _decode_mesh(geobuf, vcount, icount, fvf):
    gp = 0

    def align():
        nonlocal gp
        a = _u16(geobuf, gp)
        gp += 2 + a

    def probe16(bytecount):
        pred = (16 - ((vcount * bytecount) % 16) - 2) & 0xFFFF
        end = gp + vcount * bytecount
        return end + 2 <= len(geobuf) and _u16(geobuf, end) == pred

    verts = norms = uv0 = None
    if fvf & 1:
        align()
        if probe16(8):
            raw = np.frombuffer(geobuf, "<i2", vcount * 4, gp).reshape(-1, 4)[:, :3]
            verts = raw.astype(np.float32) / 32767.0
            gp += vcount * 8
        else:
            verts = np.frombuffer(geobuf, "<f4", vcount * 3, gp).reshape(-1, 3).astype(np.float32)
            gp += vcount * 12
    if fvf & 2:
        align()
        raw = np.frombuffer(geobuf, "i1", vcount * 4, gp).reshape(-1, 4)[:, :3]
        norms = raw.astype(np.float32) / 127.0
        gp += vcount * 4
    for flag in (4, 8, 16, 32, 64):
        if fvf & flag:
            align()
            gp += vcount * 4

    def read_uv():
        nonlocal gp
        align()
        if probe16(4):
            raw = np.frombuffer(geobuf, "<i2", vcount * 2, gp).reshape(-1, 2)
            uv = raw.astype(np.float32) / 32767.0
            gp += vcount * 4
        else:
            uv = np.frombuffer(geobuf, "<f4", vcount * 2, gp).reshape(-1, 2).astype(np.float32)
            gp += vcount * 8
        return uv

    if fvf & 128:
        uv0 = read_uv()
        uv0[:, 1] = 1.0 - uv0[:, 1]
    if fvf & 256:
        read_uv()
    if fvf & 512:
        align()
        pred = (16 - ((vcount * 4) % 16) - 2) & 0xFFFF
        gp += vcount * 4 if (gp + vcount * 4 + 2 <= len(geobuf) and _u16(geobuf, gp + vcount * 4) == pred) else vcount * 8
    if fvf & 1024:
        align()
        gp += vcount * 8
    idx = np.frombuffer(geobuf, "<u2", icount, len(geobuf) - icount * 2).astype(np.int64)
    return verts, norms, uv0, idx


def parse_pig(data):
    nodes = []
    pos = 4
    node_count = _u16(data, pos)
    pos += 2
    for _ in range(node_count):
        pos += 4
        pos, name = _read_str(data, pos)
        pos += 1
        parent = _i16(data, pos)
        pos += 2
        p = struct.unpack_from("<3f", data, pos)
        pos += 12
        q = struct.unpack_from("<4f", data, pos)
        pos += 16
        s = struct.unpack_from("<3f", data, pos)
        pos += 12
        pos += 6
        nodes.append({"name": name, "parent": parent, "pos": p, "quat": q, "scale": s})
    pos += 1
    object_count = _u16(data, pos)
    pos += 2
    objects = []
    mat_diff = {}
    for _ in range(object_count):
        pos += 4
        node_id = _i32(data, pos)
        pos += 4
        lod_count = _u16(data, pos)
        pos += 2
        meshes = []
        for _l in range(lod_count):
            lod_num = data[pos]
            pos += 1
            pos += 4
            edata = _i16(data, pos)
            pos += 2
            pos += 24
            mesh_count = _u16(data, pos)
            pos += 2
            for _m in range(mesh_count):
                pos += 4
                bitflags = _u32(data, pos)
                pos += 4
                fvf = _i32(data, pos)
                pos += 4
                pos += 12
                if bitflags & 1:
                    mp = struct.unpack_from("<3f", data, pos)
                    ms = struct.unpack_from("<3f", data, pos + 12)
                    pos += 24
                else:
                    mp = (0.0, 0.0, 0.0)
                    ms = (1.0, 1.0, 1.0)
                vcount = _u16(data, pos)
                pos += 2
                icount = _i32(data, pos)
                pos += 4
                pos, mat = _read_str(data, pos)
                tex_count = _i16(data, pos)
                pos += 2
                for _t in range(tex_count):
                    pos, _tname = _read_str(data, pos)
                    if _t == 0 and _tname:
                        mat_diff.setdefault(mat.lower(), _tname)
                pos += 1
                buf_size = _i32(data, pos)
                pos += 4
                if buf_size == 0:
                    csize, usize = struct.unpack_from("<II", data, pos)
                    pos += 8
                    geobuf = _lz4(data[pos : pos + csize], usize)
                    pos += csize
                else:
                    geobuf = data[pos : pos + buf_size]
                    pos += buf_size
                verts, norms, uv0, idx = _decode_mesh(geobuf, vcount, icount, fvf)
                meshes.append({"lod": lod_num, "mat": mat, "pos": mp, "scale": ms, "v": verts, "n": norms, "uv": uv0, "i": idx})
            for _e in range(edata):
                if pos + 8 > len(data):
                    break
                esize = _i32(data, pos + 4)
                pos += 8
                if esize == 0:
                    pos += 8
                    pos += _i32(data, pos - 4)
                else:
                    pos += esize
        objects.append({"node_id": node_id, "meshes": meshes})
    return nodes, objects, mat_diff


def mat4_from_trs(p, q, s):
    x, y, z, w = q
    r = np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ],
        dtype=np.float64,
    )
    m = np.eye(4)
    m[:3, :3] = r * np.array(s, dtype=np.float64)[None, :]
    m[:3, 3] = p
    return m


def node_matrices(nodes):
    cache = [None] * len(nodes)

    def get(i):
        if cache[i] is None:
            n = nodes[i]
            local = mat4_from_trs(n["pos"], n["quat"], n["scale"])
            cache[i] = get(n["parent"]) @ local if n["parent"] >= 0 else local
        return cache[i]

    return [get(i) for i in range(len(nodes))]


def pig_to_vcar(x, y, z):
    return np.array([x, z, -y])


def chain_names(nodes, idx):
    out = []
    while idx >= 0:
        out.append(nodes[idx]["name"])
        idx = nodes[idx]["parent"]
    return out


_WHEEL_RE = re.compile(r"wheel[_\s-]?(fl|fr|bl|br|rl|rr)", re.I)
_WHEEL_MAP = {"fl": "fl", "fr": "fr", "bl": "rl", "br": "rr", "rl": "rl", "rr": "rr"}


def wheel_slot(nodes, idx):
    name = nodes[idx]["name"].lower()
    if "caliper" in name:
        return None
    for nm in chain_names(nodes, idx):
        m = _WHEEL_RE.search(nm)
        if m:
            return _WHEEL_MAP[m.group(1).lower()]
    return None


def is_glass_mat(mn):
    mn = mn.lower()
    return ("glass" in mn or "window" in mn) and not any(t in mn for t in ("trim", "border", "headlight"))


# ---------- car table ----------
PAINT = {
    "ferrari_laferrari": "#d6141c",
    "ferrari_fxx": "#e01b1b",
    "maserati_mc12": "#e9ecf2",
    "ford_gt": "#1559c7",
    "mclaren_p1": "#ff6a00",
    "koenigsegg_one": "#e9edf0",
    "lamborghini_veneno": "#8e9aa3",
    "pagani_huayra": "#d8dde2",
    "bugattiveyron_sportvitesse": "#1b2f6e",
    "ssc_tuatara": "#f2f4f6",
    "lykan_hypersport": "#c8102e",
    "nissan_gtr_nismo": "#b9bec4",
    "jaguar_f_type": "#1e6b46",
    "mercedes_sls_amg_final_edition": "#c7ccd1",
    "dodge_challenger_srt": "#f47a1f",
    "mazda_furai": "#f0f0ea",
    "lamborghini_urus": "#e8c11c",
    "renault_clio_rs": "#f2c31a",
}

A8_BASES = [
    {
        "id": "lemans",
        "name": "Легенды Ле-Мана",
        "tagline": "Гиперкары и трековые омологаты",
        "accent": "#ff4d2e",
        "cars": [
            ("laferrari", "ferrari_laferrari", "Ferrari LaFerrari", "S", 12000, (5, 5, 5, 4), "Гибридный флагман из Маранелло: 963 л.с. и активная аэродинамика."),
            ("fxx", "ferrari_fxx", "Ferrari FXX", "S", 11500, (5, 5, 4, 5), "Трековый прототип на базе Enzo: только для избранных."),
            ("mc12", "maserati_mc12", "Maserati MC12", "S", 10500, (5, 4, 4, 4), "Длиннохвостый GT1-чемпион из Модены."),
            ("gt", "ford_gt", "Ford GT", "A", 7000, (4, 4, 4, 4), "Американский суперкар, рождённый в Ле-Мане."),
            ("p1", "mclaren_p1", "McLaren P1", "S", 12500, (5, 5, 5, 5), "Гибридный гиперкар с настраиваемой аэродинамикой."),
            ("one", "koenigsegg_one", "Koenigsegg One:1", "S", 13000, (5, 5, 4, 5), "Мегаватт мощности и ровно одна лошадиная сила на килограмм."),
        ],
    },
    {
        "id": "hyper",
        "name": "Гиперкары",
        "tagline": "Вершина скорости и цены",
        "accent": "#b05cff",
        "cars": [
            ("veneno", "lamborghini_veneno", "Lamborghini Veneno", "S", 13500, (5, 5, 4, 5), "Крылатый бык к юбилею марки — всего 12 экземпляров."),
            ("huayra", "pagani_huayra", "Pagani Huayra", "S", 12000, (5, 4, 5, 4), "Аэродинамика из углерода и твидовый салон."),
            ("veyron", "bugattiveyron_sportvitesse", "Bugatti Veyron", "S", 11500, (5, 5, 3, 4), "16 цилиндров, четыре турбины и 407 км/ч."),
            ("tuatara", "ssc_tuatara", "SSC Tuatara", "S", 13000, (5, 5, 4, 5), "Обтекаемый гиперкар с рекордной аэродинамикой."),
            ("lykan", "lykan_hypersport", "W Motors Lykan", "S", 14000, (5, 5, 4, 5), "Арабский гиперкар с алмазными фарами."),
        ],
    },
    {
        "id": "streets",
        "name": "Улица и трек",
        "tagline": "Заряженные спорткары на каждый день",
        "accent": "#2fc4ff",
        "cars": [
            ("gtr", "nissan_gtr_nismo", "Nissan GT-R Nismo", "A", 6500, (4, 4, 5, 4), "Два турбо, полный привод и электроника-волшебник."),
            ("ftype", "jaguar_f_type", "Jaguar F-Type", "A", 5500, (4, 4, 4, 3), "Британский родстер с компрессорным V8."),
            ("sls", "mercedes_sls_amg_final_edition", "Mercedes SLS AMG", "A", 7000, (5, 4, 4, 4), "Последняя серия Gullwing с атмосферным V8."),
            ("srt", "dodge_challenger_srt", "Dodge Challenger SRT", "B", 4200, (4, 4, 3, 4), "Американский маскл-кар с компрессором."),
            ("furai", "mazda_furai", "Mazda Furai", "A", 6800, (4, 4, 5, 4), "Концепт на роторном двигателе, созданный для трека."),
            ("urus", "lamborghini_urus", "Lamborghini Urus", "B", 4800, (4, 3, 4, 4), "Первый супер-SUV с бычьим характером."),
            ("clio", "renault_clio_rs", "Renault Clio RS", "C", 1200, (3, 3, 5, 3), "Французский горячий хэтч: лёгкий и дерзкий."),
        ],
    },
]


def hex_rgb(h):
    h = h.lstrip("#")
    return np.array([int(h[i : i + 2], 16) for i in (0, 2, 4)], dtype=np.float32) / 255.0


def make_car_assets(obb, slug, paint_hex):
    pig = obb.read(f"models/car_{slug}_low.pig")
    nodes, objects, mat_tex = parse_pig(pig)
    mats_world = node_matrices(nodes)
    root = obb.namelist()
    low = {n.split("/")[-1].lower(): n for n in root if n.startswith("textures_android/") and not n.endswith("__alpha")}

    def read_tex(name):
        if not name:
            return None
        key = name.split("/")[-1].lower()
        if key in low:
            return decode_kty(obb.read(low[key]))
        return None

    # determine occ / df textures from materials
    occ_name = df_name = None
    for mn, dn in mat_tex.items():
        if not dn:
            continue
        if "carpaint" in mn and occ_name is None:
            occ_name = dn
        if (df_name is None) and ("_df.tga" in dn.lower() or "df_occ" in dn.lower()):
            df_name = dn
    if occ_name is None:
        for mn, dn in mat_tex.items():
            if dn and "_occ" in dn.lower():
                occ_name = dn
                break
    if df_name is None:
        for mn, dn in mat_tex.items():
            if dn and ("_df" in dn.lower()):
                df_name = dn
                break
    # some models omit texture refs in PIG: derive sibling names by convention
    if occ_name is None and df_name:
        base = df_name.rsplit(".", 1)[0]
        for cand in (base.replace("_df", "_occ") + ".tga", base + "_occ.tga"):
            if cand.lower() in low:
                occ_name = cand
                break
    if df_name is None and occ_name:
        base = occ_name.rsplit(".", 1)[0]
        for cand in (base.replace("_occ", "_df") + ".tga", base + "_df.tga"):
            if cand.lower() in low:
                df_name = cand
                break
    occ_img = read_tex(occ_name)
    df_img = read_tex(df_name)
    # normal map sibling: <stem>_df_nm / <stem>_nm etc.
    nm_img = None
    if df_name or occ_name:
        base = (df_name or occ_name).rsplit(".", 1)[0]
        stem = base
        for suf in ("_df_occ", "_occ_df", "_df", "_occ"):
            if stem.lower().endswith(suf):
                stem = stem[: -len(suf)]
                break
        cands = [base + "_nm.tga", stem + "_df_nm.tga", stem + "_nm.tga", base.replace("_df", "") + "_nm.tga"]
        for cand in cands:
            if cand.lower() in low:
                nm_img = decode_kty(obb.read(low[cand.lower()]))
                break
    if occ_img is None or df_img is None:
        raise RuntimeError(f"{slug}: occ={occ_name} df={df_name} missing")

    # atlas: left = tinted occ, right = df
    HW, HH = 1024, 1024
    occ = np.asarray(occ_img.convert("RGB").resize((HW, HH), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0
    df = np.asarray(df_img.convert("RGB").resize((HW, HH), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0
    paint = hex_rgb(paint_hex)
    sat = occ.max(axis=2) - occ.min(axis=2)
    keep = np.clip((sat - 0.12) / 0.12, 0.0, 1.0)[..., None]
    tint = occ * paint[None, None, :]
    # slight contrast on paint to keep panel lines readable
    tint = np.clip(tint ** 0.95 * 1.02, 0.0, 1.0)
    occ_p = occ * keep + tint * (1.0 - keep)
    atlas = np.concatenate([occ_p, df], axis=1)
    atlas_img = Image.fromarray(np.round(atlas * 255.0).astype(np.uint8), "RGB")

    # detail texture: 2T x T; left = normal.xy + rough, right = metal
    T = 512
    det = np.zeros((T, T * 2, 3), dtype=np.uint8)
    if nm_img is not None:
        nm = np.asarray(nm_img.convert("RGB").resize((T, T), Image.Resampling.LANCZOS), dtype=np.uint8)
        det[:, :T, 0] = nm[..., 0]
        det[:, :T, 1] = nm[..., 1]
    else:
        det[:, :T, 0] = 128
        det[:, :T, 1] = 128
    det[:, :T, 2] = 190
    det[:, T:, 0] = 170
    det_img = Image.fromarray(det, "RGB")

    # build parts
    parts = {k: {"pos": [], "nrm": [], "uv": [], "col": [], "mr": [], "flags": [], "idx": [], "pivot": np.zeros(3, dtype=np.float32), "nverts": 0} for k in PARTS}
    pivots = {k: None for k in PARTS}

    def push(part, pos, nrm, uv, idx, col, metal, rough, flags):
        p = parts[part]
        p["pos"].append(pos)
        p["nrm"].append(nrm)
        p["uv"].append(uv)
        p["col"].append(np.tile(np.array([col[0], col[1], col[2], 1.0], dtype=np.float32), (len(pos), 1)))
        p["mr"].append(np.tile(np.array([metal, rough], dtype=np.float32), (len(pos), 1)))
        p["flags"].append(np.full(len(pos), flags, dtype=np.uint8))
        p["idx"].append(idx + p["nverts"])
        p["nverts"] += len(pos)

    def mesh_world(nid, m):
        M = mats_world[nid]
        local = m["v"].astype(np.float64) * np.array(m["scale"]) + np.array(m["pos"])
        w = local @ M[:3, :3].T + M[:3, 3]
        return np.stack([w[:, 0], w[:, 2], -w[:, 1]], axis=1).astype(np.float32)

    # reference bbox from chassis meshes; stray meshes (broken node transforms in some source models) get clipped/dropped
    ref = []
    for o in objects:
        nd = nodes[o["node_id"]]
        nm = nd["name"].lower()
        if "chassis" in nm and not wheel_slot(nodes, o["node_id"]):
            for m in o["meshes"]:
                if m["v"] is not None and "shadow" not in m["mat"].lower() and "glass" not in m["mat"].lower() and "glow" not in m["mat"].lower():
                    if m["lod"] == min(x["lod"] for x in o["meshes"]):
                        ref.append(mesh_world(o["node_id"], m))
    if ref:
        rp = np.concatenate(ref)
        lo = rp.min(axis=0) - np.array([0.35, 0.3, 0.35], dtype=np.float32)
        hi = rp.max(axis=0) + np.array([0.35, 0.55, 0.35], dtype=np.float32)
    else:
        lo = hi = None

    for obj in objects:
        nid = obj["node_id"]
        node = nodes[nid]
        meshes = obj["meshes"]
        if not meshes or "shadow" in node["name"].lower():
            continue
        min_lod = min(m["lod"] for m in meshes)
        M = mats_world[nid]
        M3 = M[:3, :3]
        N3 = np.linalg.inv(M3).T
        slot = wheel_slot(nodes, nid)
        for m in meshes:
            mn = m["mat"].lower()
            if m["lod"] != min_lod or mn == "shadow" or m["v"] is None:
                continue
            ms = np.array(m["scale"], dtype=np.float64)
            mp = np.array(m["pos"], dtype=np.float64)
            local = m["v"].astype(np.float64) * ms[None, :] + mp[None, :]
            world = local @ M3.T + M[:3, 3][None, :]
            pos = np.stack([world[:, 0], world[:, 2], -world[:, 1]], axis=1).astype(np.float32)
            if m["n"] is not None:
                nw = m["n"].astype(np.float64) @ N3.T
                nrm_all = np.stack([nw[:, 0], nw[:, 2], -nw[:, 1]], axis=1).astype(np.float32)
            else:
                nrm_all = np.zeros_like(pos)
            uv_all = m["uv"].astype(np.float32) if m["uv"] is not None else np.zeros((len(pos), 2), dtype=np.float32)
            idx_all = m["i"]
            if not slot:
                keep = np.all((pos >= lo) & (pos <= hi), axis=1) if lo is not None else np.ones(len(pos), bool)
                tri = idx_all.reshape(-1, 3)
                tri_in = keep[tri].all(axis=1)
                if not tri_in.all():
                    if tri_in.mean() < 0.6:
                        continue
                    tri = tri[tri_in]
                    used = np.unique(tri)
                    remap = np.full(len(pos), -1, dtype=np.int64)
                    remap[used] = np.arange(len(used))
                    idx_all = remap[tri].reshape(-1)
                    pos = pos[used]
                    nrm_all = nrm_all[used]
                    uv_all = uv_all[used]
            nrm = nrm_all
            uv = uv_all
            idx = idx_all
            via = mat_tex.get(mn)
            if via and occ_name and via.lower().endswith(occ_name.lower().split("/")[-1]):
                side = "occ"
            elif via and df_name and via.lower().endswith(df_name.lower().split("/")[-1]):
                side = "df"
            else:
                side = None

            if slot:
                piv_w = np.array([M[0, 3], M[2, 3], -M[1, 3]], dtype=np.float32)
                if pivots["wheel_" + slot] is None:
                    pivots["wheel_" + slot] = piv_w
                pos = pos - piv_w[None, :]
                if side == "df":
                    uv = uv * 0.5 + 0.5
                    push("wheel_" + slot, pos, nrm, uv, idx, (1, 1, 1), 0.85, 0.55, pack_flags(True, True, False, False))
                elif side == "occ":
                    uv = uv * 0.5
                    push("wheel_" + slot, pos, nrm, uv, idx, (1, 1, 1), 0.35, 0.32, pack_flags(True, False, True, False))
                else:
                    push("wheel_" + slot, pos, nrm, uv, idx, (0.04, 0.042, 0.046), 0.15, 0.7, pack_flags(False, False, False, False))
                continue

            if is_glass_mat(mn):
                push("glass", pos, nrm, uv, idx, (0.52, 0.77, 0.85), 0.0, 0.06, 0)
            elif "glow" in mn:
                push("body", pos, nrm, uv, idx, (1.0, 0.72, 0.42), 0.0, 0.4, pack_flags(False, False, False, True))
            elif side == "occ":
                uv2 = uv * 0.5
                push("body", pos, nrm, uv2, idx, (1, 1, 1), 0.35, 0.30, pack_flags(True, False, True, False))
            elif side == "df":
                uv2 = uv * 0.5 + 0.5
                push("body", pos, nrm, uv2, idx, (1, 1, 1), 0.85, 0.55, pack_flags(True, True, False, False))
            elif "license" in mn or "plate" in mn or "numberplate" in mn:
                push("body", pos, nrm, uv, idx, (0.82, 0.84, 0.86), 0.1, 0.5, 0)
            elif "bottom" in mn:
                push("body", pos, nrm, uv, idx, (0.04, 0.042, 0.046), 0.1, 0.85, 0)
            elif via is None:
                # black trim / interior / tyre fallback
                push("body", pos, nrm, uv, idx, (0.035, 0.036, 0.04), 0.15, 0.6, 0)
            else:
                push("body", pos, nrm, uv, idx, (0.45, 0.45, 0.47), 0.2, 0.55, 0)

    # ensure wheels exist, pivot to body-relative and shift all to ground centre
    body_pos = np.concatenate(parts["body"]["pos"]).astype(np.float64)
    mn = body_pos.min(axis=0)
    mx = body_pos.max(axis=0)
    # Ground reference includes the wheels (their vertices are local to the pivot, which can
    # sit lower than the body after scaling), so tyres rest on y = 0 instead of sinking in.
    min_y = mn[1]
    for k in PARTS:
        if k.startswith("wheel") and pivots[k] is not None and parts[k]["pos"]:
            wp = np.concatenate(parts[k]["pos"]).astype(np.float64)
            min_y = min(min_y, float(pivots[k][1] + wp[:, 1].min()))
    shift = np.array([-(mn[0] + mx[0]) * 0.5, -min_y, -(mn[2] + mx[2]) * 0.5], dtype=np.float32)
    for k in PARTS:
        if k.startswith("wheel"):
            pv = pivots[k]
            if pv is None:
                raise RuntimeError(f"{slug}: missing wheel {k}")
            parts[k]["pivot"] = (pv + shift).astype(np.float32)
            if not parts[k]["pos"]:
                raise RuntimeError(f"{slug}: empty wheel {k}")
        else:
            parts[k]["pos"] = [x + shift[None, :] for x in parts[k]["pos"]]
    # glass may be empty on some cars? vcar requires all 6 parts non-empty: synthesize tiny hidden glass if needed
    if not parts["glass"]["pos"]:
        parts["glass"]["pos"].append(np.zeros((3, 3), dtype=np.float32))
        parts["glass"]["nrm"].append(np.tile(np.array([0, 1, 0], dtype=np.float32), (3, 1)))
        parts["glass"]["uv"].append(np.zeros((3, 2), dtype=np.float32))
        parts["glass"]["col"].append(np.zeros((3, 4), dtype=np.float32))
        parts["glass"]["mr"].append(np.zeros((3, 2), dtype=np.float32))
        parts["glass"]["flags"].append(np.zeros(3, dtype=np.uint8))
        parts["glass"]["idx"].append(np.zeros(3, dtype=np.int64))
        parts["glass"]["nverts"] = 3

    out_parts = []
    for k in PARTS:
        p = parts[k]
        out_parts.append({
            "pos": np.concatenate(p["pos"]).astype(np.float32),
            "nrm": np.concatenate(p["nrm"]).astype(np.float32),
            "uv": np.concatenate(p["uv"]).astype(np.float32),
            "col": np.concatenate(p["col"]).astype(np.float32),
            "mr": np.concatenate(p["mr"]).astype(np.float32),
            "flags": np.concatenate(p["flags"]).astype(np.uint8),
            "idx": np.concatenate(p["idx"]).astype(np.int64),
            "pivot": p["pivot"].astype(np.float32),
        })
    return out_parts, atlas_img, det_img, nm_img is not None


def main():
    obb = zipfile.ZipFile(OBB)
    mpath = os.path.join(OUT, "manifest.json")
    manifest = json.load(open(mpath, encoding="utf-8"))
    manifest["bases"] = [b for b in manifest["bases"] if b["id"] not in {a["id"] for a in A8_BASES}]
    key = max(c["key"] for b in manifest["bases"] for c in b["cars"]) + 1
    only = set(sys.argv[1:])
    for base in A8_BASES:
        bdir = os.path.join(OUT, base["id"])
        os.makedirs(bdir, exist_ok=True)
        mb = next((b for b in manifest["bases"] if b["id"] == base["id"]), None) or {"id": base["id"], "name": base["name"], "tagline": base["tagline"], "accent": base["accent"], "cars": []}
        mb.update(name=base["name"], tagline=base["tagline"], accent=base["accent"])
        for (cid, slug, name, cls, price, stats, blurb) in base["cars"]:
            if only and cid not in only:
                key += 1
                continue
            print("build", slug, flush=True)
            parts, atlas_img, det_img, has_nm = make_car_assets(obb, slug, PAINT[slug])
            vcar = build_vcar(parts)
            vname = f"{base['id']}/{cid}.vcar"
            tname = f"{base['id']}/{cid}.webp"
            dname = f"{base['id']}/{cid}_d.webp"
            open(os.path.join(OUT, vname), "wb").write(vcar)
            atlas_img.save(os.path.join(OUT, tname), "WEBP", quality=82, method=4)
            det_img.save(os.path.join(OUT, dname), "WEBP", quality=80, method=4)
            wpos = [p["pos"] + (p["pivot"][None, :] if PARTS[i].startswith("wheel") else 0.0) for i, p in enumerate(parts)]
            xs = np.concatenate([w[:, 0] for w in wpos])
            ys = np.concatenate([w[:, 1] for w in wpos])
            zs = np.concatenate([w[:, 2] for w in wpos])
            tris = sum(len(p["idx"]) // 3 for p in parts)
            entry = {
                "id": cid,
                "key": key,
                "name": name,
                "class": cls,
                "price": price,
                "stats": {"speed": stats[0], "accel": stats[1], "handling": stats[2], "nitro": stats[3]},
                "blurb": blurb,
                "model": vname,
                "tex": tname,
                "detail": dname,
                "tris": tris,
                "size": [round(float(zs.max() - zs.min()), 2), round(float(ys.max() - ys.min()), 2), round(float(xs.max() - xs.min()), 2)],
                "source": "Asphalt 8: Airborne (Gameloft) — user-provided OBB",
                "author": "Gameloft",
                "license": "Proprietary (demo use only)",
            }
            existing = next((i for i, c in enumerate(mb["cars"]) if c["id"] == cid), None)
            if existing is None:
                mb["cars"].append(entry)
            else:
                mb["cars"][existing] = entry
            print(f"  {key:2d} {base['id']}/{cid:8s} tris={tris:5d} vcar={len(vcar)/1024:5.0f}KB atlas={os.path.getsize(os.path.join(OUT, tname))/1024:4.0f}KB det={os.path.getsize(os.path.join(OUT, dname))/1024:4.0f}KB nm={has_nm} size={entry['size']}", flush=True)
            key += 1
        manifest["bases"] = [b for b in manifest["bases"] if b["id"] != base["id"]]
        manifest["bases"].append(mb)
    manifest.pop("_draft", None)
    json.dump(manifest, open(mpath, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("manifest updated:", mpath)


if __name__ == "__main__":
    main()
