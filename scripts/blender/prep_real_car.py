"""Blender headless prep for licensed GLB cars -> .npz geometry for build_real_cars.py.

Usage: blender -b --python scripts/blender/prep_real_car.py -- <src.glb> <out.npz> [--len 4.6]

Steps: import GLB (Draco/meshopt decoded by Blender), join, normalize (glTF axes:
front +Z, left +X, up +Y, meters, tyres on y=0), classify body/glass/wheels
from material + node names, add wheel materials by cylinder coverage, decimate
each part to a triangle budget, dedupe corners -> arrays.
Material props/atlas are handled later by scripts/build_real_cars.py from GLB JSON.
"""
import json
import re
import struct
import sys

import bpy
import numpy as np
from mathutils import Matrix

argv = sys.argv[sys.argv.index("--") + 1:]
src, out = argv[0], argv[1]
opts = {}
for i in range(2, len(argv) - 1, 2):
    opts[argv[i].lstrip("-")] = argv[i + 1]
TARGET_LEN = float(opts.get("len", "4.6"))
WHEEL_TRIS = int(opts.get("wheel-tris", "1500"))
MAX_TOTAL = int(opts.get("max-tris", "25000"))

WHEEL_SUB = ("wheel", "tire", "tyre", "pneu", "felge", "jante", "cerchio", "neumatic", "llanta", "rubber", "hubcap")
NOWHEEL_SUB = ("caliper", "calliper", "brake", "disc", "disk", "suspension", "liner", "arch")
GLASS_TERMS = ("glass", "window", "windshield", "windscreen", "vetro", "vidro", "lunette", "parabrisas")
INTERIOR_TERMS = ("interior", "cockpit", "cabin", "upholster", "headliner", "seat", "dashboard", "dashbard", "steering", "instrum", "carpet")


def glb_json(path):
    with open(path, "rb") as f:
        f.read(12)
        clen, _ = struct.unpack("<I4s", f.read(8))
        return json.loads(f.read(clen))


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


gj = glb_json(src)
gmats = gj.get("materials", [])
# node names referencing each glTF material (via parent chains)
nodes = gj.get("nodes", [])
parent = {}
for i, n in enumerate(nodes):
    for c in n.get("children", []):
        parent[c] = i


def chain_names(i, depth=3):
    out = []
    while i is not None and depth > 0:
        out.append(nodes[i].get("name", ""))
        i = parent.get(i)
        depth -= 1
    return " ".join(out)


gmat_names = [m.get("name", "") for m in gmats]
mat_nodes = [set() for _ in gmats]
for i, n in enumerate(nodes):
    if "mesh" not in n:
        continue
    ch = chain_names(i)
    for pr in gj["meshes"][n["mesh"]].get("primitives", []):
        if "material" in pr:
            mat_nodes[pr["material"]].add(ch)
GENERIC_NAME = re.compile(r"^(mat[_-]?\d+(?:[_-]\d+)*|material(?:[._]\d+)?|default.*|none)$")
mat_full = []
for i in range(len(gmats)):
    nm = gmat_names[i].lower()
    if GENERIC_NAME.match(nm):
        mat_full.append(gmat_names[i] + " " + " ".join(sorted(mat_nodes[i])))
    else:
        mat_full.append(gmat_names[i])


def mclass(gi):
    if gi < 0:
        return "body"
    m = gmats[gi]
    full = mat_full[gi]
    nm = gmat_names[gi].lower()
    full_l = full.lower()
    if any(k in full_l for k in INTERIOR_TERMS):
        return "drop"
    toks = set(norm_tokens(full))
    pbr = m.get("pbrMetallicRoughness", {})
    ext = m.get("extensions", {})
    tr = ext.get("KHR_materials_transmission", {}).get("transmissionFactor", 0.0)
    alpha = m.get("alphaMode", "OPAQUE")
    base = pbr.get("baseColorFactor", [1, 1, 1, 1])
    if any(k in nm for k in NOWHEEL_SUB):
        return "nospin"
    if wheel_keyword(full) and "trim" not in nm and "carpaint" not in nm:
        return "wheel"
    red = red_like(base, nm)
    neutral = max(base[:3]) - min(base[:3]) < 0.18
    glass_term = any(k in toks for k in GLASS_TERMS) or any(k in nm for k in GLASS_TERMS)
    if not red:
        if tr > 0.2:
            return "glass"
        if glass_term and alpha in ("BLEND", "MASK") and neutral:
            return "glass"
    return "body"


tclass = [mclass(g) for g in range(len(gmats))]
for g in range(len(gmats)):
    print(f"MAT {g:2} {tclass[g]:6} {gmat_names[g][:58]}")

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
bpy.context.view_layer.update()
objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
assert objs, "no mesh objects"

world_mats = []
for o in objs:
    if o.data.users > 1:
        o.data = o.data.copy()
    mw = o.matrix_world.copy()
    world_mats.append((o, mw))
for o, mw in world_mats:
    neg = mw.determinant() < 0
    o.data.transform(mw)
    if neg:
        try:
            o.data.flip_normals()
        except Exception:
            pass
for o in list(bpy.context.scene.objects):
    if o.type != "MESH":
        bpy.data.objects.remove(o, do_unlink=True)
for o in objs:
    o.parent = None
    o.matrix_world = Matrix.Identity(4)
bpy.context.view_layer.update()
for o in objs:
    me = o.data
    while len(me.uv_layers) > 1:
        me.uv_layers.remove(me.uv_layers[-1])
    if not me.uv_layers:
        me.uv_layers.new(name="UVMap")
    me.uv_layers[0].name = "UVMap"
    for p in me.polygons:
        p.use_smooth = True

bpy.ops.object.select_all(action="DESELECT")
for o in objs:
    o.select_set(True)
bpy.context.view_layer.objects.active = objs[0]
if len(objs) > 1:
    bpy.ops.object.join()
car = bpy.context.view_layer.objects.active
me = car.data
me.calc_loop_triangles()

nv = len(me.vertices)
nl = len(me.loops)
nt = len(me.loop_triangles)
vco = np.empty(nv * 3, dtype=np.float32)
me.vertices.foreach_get("co", vco)
vco = vco.reshape(nv, 3)
loop_vert = np.empty(nl, dtype=np.int32)
me.loops.foreach_get("vertex_index", loop_vert)
uv = np.empty(nl * 2, dtype=np.float32)
me.uv_layers[0].data.foreach_get("uv", uv)
uv = uv.reshape(nl, 2)
tri_loops = np.empty(nt * 3, dtype=np.int32)
me.loop_triangles.foreach_get("loops", tri_loops)
tri_loops = tri_loops.reshape(nt, 3)
tri_mat = np.empty(nt, dtype=np.int32)
me.loop_triangles.foreach_get("material_index", tri_mat)
vg = np.stack([vco[:, 0], vco[:, 2], -vco[:, 1]], axis=1).astype(np.float32)
lv = loop_vert[tri_loops]

slot_to_g = []
used = set()
for slot in car.material_slots:
    mat = slot.material
    bname = mat.name if mat else ""
    hit = None
    for i, gm in enumerate(gmats):
        if gm.get("name", "") == bname:
            if i not in used:
                hit = i
                break
            hit = i
            break
    if hit is None:
        cands = [i for i in range(len(gmats)) if gmats[i].get("name", "").startswith(bname[:40])]
        if cands:
            hit = cands[0]
    if hit is not None:
        used.add(hit)
    slot_to_g.append(hit)
print("SLOTS", len(slot_to_g), "unmatched", slot_to_g.count(None))
slot_g = np.array([g if g is not None else -1 for g in slot_to_g], dtype=np.int32)
tri_gmat = slot_g[tri_mat]

cls_of_g = np.array([tclass[g] if g >= 0 else "body" for g in range(max(len(gmats), 1))])
tri_cls = np.array([cls_of_g[g] if g >= 0 else "body" for g in tri_gmat])
keep_tris = tri_cls != "drop"
keep_verts = np.unique(lv[keep_tris].ravel())
ext = vg[keep_verts].max(axis=0) - vg[keep_verts].min(axis=0)
if ext[0] > ext[2]:
    vg = np.stack([vg[:, 2], vg[:, 1], -vg[:, 0]], axis=1)
    ext = vg[keep_verts].max(axis=0) - vg[keep_verts].min(axis=0)
length = float(ext[2])
scale = TARGET_LEN / max(length, 1e-6)
mn = vg[keep_verts].min(axis=0)
mx = vg[keep_verts].max(axis=0)
c = (mn + mx) * 0.5
vg = (vg - np.array([c[0], mn[1], c[2]], dtype=np.float32)) * scale
kv = vg[keep_verts]
ext = kv.max(axis=0) - kv.min(axis=0)
print(f"NORM len={ext[2]:.2f} height={ext[1]:.2f} width={ext[0]:.2f} scale={scale:.4f}")
# re-center laterally / longitudinally so bbox center is origin
vg[:, 0] -= (kv[:, 0].min() + kv[:, 0].max()) * 0.5
vg[:, 2] -= (kv[:, 2].min() + kv[:, 2].max()) * 0.5
kv = vg[keep_verts]
mn = kv.min(axis=0)
mx = kv.max(axis=0)
ext = mx - mn


p0, p1, p2 = vg[lv[:, 0]], vg[lv[:, 1]], vg[lv[:, 2]]
cen = (p0 + p1 + p2) / 3.0
area = 0.5 * np.linalg.norm(np.cross(p1 - p0, p2 - p0), axis=1)

# drop oversized helper planes authored under a "black" material (e.g. gallardo stray quad/underbody sheets)
black_g = np.array([gmat_names[g] == "black" if g >= 0 else False for g in range(len(gmats))], dtype=bool)
if black_g.any():
    flat_black = (area > 0.2) & black_g[np.clip(tri_gmat, 0, len(gmats) - 1)]
    if flat_black.any():
        tri_cls = tri_cls.copy()
        tri_cls[flat_black] = "drop"
        print(f"DROP BLACK PLANES tris={int(flat_black.sum())}")

tri_glass = tri_cls == "glass"


half_w = float(ext[0]) * 0.5
half_l = float(ext[2]) * 0.5
H = float(ext[1])
quad_id = np.where(cen[:, 2] > 0.0, np.where(cen[:, 0] > 0.0, 0, 1), np.where(cen[:, 0] > 0.0, 2, 3))
wheel_tri = np.zeros(nt, dtype=bool)
wheel_q = [None, None, None, None]
band_x = 0.42 * half_w
for g in range(len(gmats)):
    if tclass[g] != "wheel":
        continue
    gm = tri_gmat == g
    if not gm.any():
        continue
    for q in range(4):
        sel = gm & (quad_id == q)
        if int(sel.sum()) < 12:
            continue
        pts = vg[lv[sel].ravel()]
        bpts = pts[np.abs(pts[:, 0]) > band_x]
        if len(bpts) < 12:
            continue
        lo, hi = pts.min(0), pts.max(0)
        if (hi[2] - lo[2]) > 0.36 * TARGET_LEN or (hi[1] - lo[1]) > 0.70 * H or lo[0] * np.sign(hi[0]) < 0.30 * half_w:
            continue
        blo, bhi = bpts.min(0), bpts.max(0)
        dz = float(bhi[2] - blo[2])
        dy = float(bhi[1] - blo[1])
        if not (0.08 * TARGET_LEN < dz < 0.30 * TARGET_LEN and 0.08 * TARGET_LEN < dy < 0.30 * TARGET_LEN):
            continue
        if max(dz, dy) > 1.8 * min(dz, dy):
            continue
        cy = float(blo[1] + bhi[1]) * 0.5
        cz = float(blo[2] + bhi[2]) * 0.5
        if cy > 0.40 * H or abs(cz) < 0.16 * TARGET_LEN:
            continue
        zlo, zhi = cz - dz * 0.58, cz + dz * 0.58
        ylo, yhi = cy - dy * 0.58, cy + dy * 0.58
        cc = cen[sel]
        inside = (cc[:, 2] > zlo) & (cc[:, 2] < zhi) & (cc[:, 1] > ylo) & (cc[:, 1] < yhi) & (np.abs(cc[:, 0]) > 0.30 * half_w)
        ids = np.nonzero(sel)[0][inside]
        if len(ids) < 10:
            continue
        sub = np.zeros(nt, dtype=bool)
        sub[ids] = True
        sp = vg[lv[sub].ravel()]
        slo, shi = sp.min(0), sp.max(0)
        r = float(max(shi[1] - slo[1], shi[2] - slo[2])) * 0.5
        hw = float(shi[0] - slo[0]) * 0.5
        if not (0.20 < r < 0.55 and 0.05 < hw < 0.35):
            continue
        wheel_tri |= sub
        wheel_q[q] = True if wheel_q[q] is None else wheel_q[q]
        wheel_q[q] = sub if isinstance(wheel_q[q], bool) else (wheel_q[q] | sub)

wheels = []
for q in range(4):
    if wheel_q[q] is None:
        wheels.append(None)
        continue
    pts = vg[lv[wheel_q[q]].ravel()]
    lo, hi = pts.min(0), pts.max(0)
    ctr = (lo + hi) * 0.5
    r = float(max(hi[1] - lo[1], hi[2] - lo[2])) * 0.5
    hw = float(hi[0] - lo[0]) * 0.5
    wheels.append({"p": ctr.astype(np.float32), "r": r, "hw": max(hw, 0.06)})

if any(w is None for w in wheels):
    print("WARN wheel detection incomplete", [w is not None for w in wheels])

# add unnamed wheel materials (rims, tires) whose area lies inside detected wheel cylinders
if any(w is not None for w in wheels):
    cyl = np.zeros(nt, dtype=bool)
    for w in wheels:
        if w is None:
            continue
        dy = cen[:, 1] - w["p"][1]
        dz = cen[:, 2] - w["p"][2]
        cyl |= ((dy * dy + dz * dz) < (w["r"] * 1.42) ** 2) & (np.abs(cen[:, 0] - w["p"][0]) < w["hw"] * 1.55 + 0.04)
    added = []
    add_mask = np.zeros(nt, dtype=bool)
    for g in range(len(gmats)):
        if tclass[g] in ("glass", "nospin") or np.any(wheel_tri & (tri_gmat == g)):
            continue
        gm = tri_gmat == g
        if not gm.any():
            continue
        tot = float(area[gm].sum())
        frac = float(area[gm & cyl].sum()) / max(tot, 1e-9)
        if frac > 0.65 and int((gm & cyl).sum()) > 30:
            tclass[g] = "wheel"
            add_mask |= gm & cyl
            added.append((g, gmat_names[g][:40], round(frac, 2)))
    if added:
        print("WHEEL MATS BY COVERAGE", added)
        wheel_tri |= add_mask
        for q in range(4):
            if wheel_q[q] is None:
                continue
            addq = add_mask & (quad_id == q)
            if not addq.any():
                continue
            pts = vg[lv[(wheel_q[q] | addq)].ravel()]
            lo, hi = pts.min(0), pts.max(0)
            wheels[q] = {"p": ((lo + hi) * 0.5).astype(np.float32), "r": float(max(hi[1] - lo[1], hi[2] - lo[2])) * 0.5, "hw": max(float(hi[0] - lo[0]) * 0.5, 0.06)}

# fallback wheels from bbox
if any(w is None for w in wheels):
    print("WHEEL FALLBACK used for", [i for i, w in enumerate(wheels) if w is None])
    W, R = ext[0], ext[1] * 0.2
    est = [
        {"p": np.array([W * 0.5 - 0.1, R, TARGET_LEN * 0.31], dtype=np.float32), "r": float(R), "hw": 0.14},
        {"p": np.array([-W * 0.5 + 0.1, R, TARGET_LEN * 0.31], dtype=np.float32), "r": float(R), "hw": 0.14},
        {"p": np.array([W * 0.5 - 0.1, R, -TARGET_LEN * 0.31], dtype=np.float32), "r": float(R), "hw": 0.14},
        {"p": np.array([-W * 0.5 + 0.1, R, -TARGET_LEN * 0.31], dtype=np.float32), "r": float(R), "hw": 0.14},
    ]
    for i in range(4):
        if wheels[i] is None:
            wheels[i] = est[i]
print(
    "WHEELS",
    [(np.round(w["p"], 2).tolist(), round(w["r"], 2), round(w["hw"], 2)) for w in wheels],
)

part = np.zeros(nt, dtype=np.int8)
part[tri_cls == "drop"] = -1
part[tri_glass] = 1
for wi, w in enumerate(wheels):
    p, r, hw = w["p"], w["r"], w["hw"]
    dy = cen[:, 1] - p[1]
    dz = cen[:, 2] - p[2]
    incyl = (dy * dy + dz * dz) < (r * 1.12) ** 2
    sel = wheel_tri & incyl & (np.abs(cen[:, 0] - p[0]) < hw * 1.45 + 0.05) & (part == 0)
    part[sel] = 2 + wi
left = wheel_tri & (part == 0)
if left.any():
    pp = np.array([w["p"] for w in wheels], dtype=np.float32)
    d = ((cen[left, None, :] - pp[None, :, :]) ** 2).sum(axis=2)
    part[left] = 2 + d.argmin(axis=1).astype(np.int8)
    print("STRAY WHEEL TRIS -> nearest wheel:", int(left.sum()))

full_counts = {k: int((part == k).sum()) for k in range(6)}
print("PART TRIS full-res", full_counts)

glass_budget = max(900, min(4000, int(full_counts[1] * 0.5)))
body_budget = max(4000, MAX_TOTAL - 4 * WHEEL_TRIS - glass_budget)
out_arrays = {}
total_tris = 0


def make_mesh_obj(name, pos, tris, uv_flat, mat_tri):
    me2 = bpy.data.meshes.new(name)
    me2.from_pydata(pos.tolist(), [], tris.tolist())
    me2.update()
    l2 = me2.uv_layers.new(name="UVMap")
    l2.data.foreach_set("uv", np.ascontiguousarray(uv_flat, dtype=np.float32).ravel())
    me2.polygons.foreach_set("material_index", np.ascontiguousarray(mat_tri, dtype=np.int32))
    for m in car.material_slots:
        me2.materials.append(m.material)
    me2.update()
    me2.polygons.foreach_set("use_smooth", np.ones(len(me2.polygons), dtype=bool))
    o2 = bpy.data.objects.new(name, me2)
    bpy.context.collection.objects.link(o2)
    return o2


def decimate(o2, target):
    for _ in range(6):
        cur = len(o2.data.polygons)
        if cur <= target * 1.02:
            break
        bpy.ops.object.select_all(action="DESELECT")
        o2.select_set(True)
        bpy.context.view_layer.objects.active = o2
        mod = o2.modifiers.new("dec", "DECIMATE")
        mod.decimate_type = "COLLAPSE"
        mod.ratio = max(0.02, target / float(cur))
        mod.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=mod.name)
        if len(o2.data.polygons) >= cur:
            break


def read_back(o2):
    me2 = o2.data
    me2.calc_loop_triangles()
    nv2, nl2, nt2 = len(me2.vertices), len(me2.loops), len(me2.loop_triangles)
    co = np.empty(nv2 * 3, dtype=np.float32)
    me2.vertices.foreach_get("co", co)
    co = co.reshape(nv2, 3)
    lv2 = np.empty(nl2, dtype=np.int32)
    me2.loops.foreach_get("vertex_index", lv2)
    uv2 = np.empty(nl2 * 2, dtype=np.float32)
    me2.uv_layers[0].data.foreach_get("uv", uv2)
    uv2 = uv2.reshape(nl2, 2)
    tl = np.empty(nt2 * 3, dtype=np.int32)
    me2.loop_triangles.foreach_get("loops", tl)
    tl = tl.reshape(nt2, 3)
    tm = np.empty(nt2, dtype=np.int32)
    me2.loop_triangles.foreach_get("material_index", tm)
    cn = np.empty(nl2 * 3, dtype=np.float32)
    try:
        me2.corner_normals.foreach_get("vector", cn)
    except Exception:
        me2.loops.foreach_get("normal", cn)
    cn = cn.reshape(nl2, 3)
    cverts = lv2[tl]
    cpos = co[cverts]
    cnrm = cn[tl]
    # orient normals outward: some source GLBs (f488) store inside-out vertices/normals
    fn = np.cross(cpos[:, 1] - cpos[:, 0], cpos[:, 2] - cpos[:, 0])
    bctr = (co.min(0) + co.max(0)) * 0.5
    s = np.sign(np.einsum("ij,ij->i", fn, cpos.mean(1) - bctr)) * np.linalg.norm(fn, axis=1)
    if float(s.sum()) < 0.0:
        cnrm = -cnrm
    cuv = uv2[tl]
    guv = np.stack([cuv[..., 0], 1.0 - cuv[..., 1]], axis=-1)
    return cpos, cnrm, guv, tm


def build_part(pkey, mask, target, rel_pivot=None):
    global total_tris
    idxs = np.nonzero(mask)[0]
    if len(idxs) == 0:
        for suf, shape, dt in (("pos", (0, 3), np.float32), ("nrm", (0, 3), np.float32), ("uv", (0, 2), np.float32),
                               ("mat", (0,), np.int32), ("idx", (0,), np.int32), ("area", (0,), np.float32)):
            out_arrays[pkey + "_" + suf] = np.zeros(shape, dtype=dt)
        return

    def make_and_decimate(cur_idxs):
        used_v = np.unique(lv[cur_idxs].ravel())
        remap = np.full(len(vg), -1, dtype=np.int32)
        remap[used_v] = np.arange(len(used_v), dtype=np.int32)
        pos2 = vg[used_v].copy()
        tris2 = remap[lv[cur_idxs]]
        if rel_pivot is not None:
            pos2 = pos2 - rel_pivot[None, :].astype(np.float32)
        uv_flat = uv[tri_loops[cur_idxs]].reshape(-1, 2)
        o = make_mesh_obj(pkey, pos2, tris2, uv_flat, tri_mat[cur_idxs])
        decimate(o, target)
        return o

    o2 = make_and_decimate(idxs)
    gpos, gnrm, guv, tm = read_back(o2)
    nt2 = gpos.shape[0]
    # decimation can stall on dense micro-detail meshes (separate slivers): drop those and retry once
    if pkey == "p0" and nt2 > target * 1.15:
        gt = tri_gmat[idxs]
        keep = np.ones(len(idxs), dtype=bool)
        for g in np.unique(gt):
            if g < 0:
                continue
            gm = gt == g
            if int(gm.sum()) > 2500:
                ma = float(area[idxs][gm].mean())
                if ma < 1.2e-4:
                    keep[gm] = False
                    print(f"DROP MICRO {pkey} mat={gmat_names[g][:34]} tris={int(gm.sum())} mean_area={ma:.2e}")
        if not keep.all() and keep.any():
            bpy.data.objects.remove(o2, do_unlink=True)
            idxs = idxs[keep]
            o2 = make_and_decimate(idxs)
            gpos, gnrm, guv, tm = read_back(o2)
            nt2 = gpos.shape[0]
    if nt2 > target * 1.15:
        print(f"WARN {pkey} over budget: {nt2} > {target}")
    P, N, U = gpos.reshape(-1, 3), gnrm.reshape(-1, 3), guv.reshape(-1, 2)
    M = np.repeat(tm, 3)
    N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-6)
    key = np.concatenate(
        [np.round(P * 10000.0), np.round(N * 200.0), np.round(U * 10000.0), M[:, None].astype(np.float32) * 0.001],
        axis=1,
    )
    uniq, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    gp = gpos
    tl_area = 0.5 * np.linalg.norm(np.cross(gp[:, 1] - gp[:, 0], gp[:, 2] - gp[:, 0]), axis=1)
    out_arrays[pkey + "_pos"] = P[first].astype(np.float32)
    out_arrays[pkey + "_nrm"] = N[first].astype(np.float32)
    out_arrays[pkey + "_uv"] = U[first].astype(np.float32)
    out_arrays[pkey + "_mat"] = M[first].astype(np.int32)
    out_arrays[pkey + "_idx"] = inv.reshape(-1).astype(np.int32)
    out_arrays[pkey + "_area"] = tl_area.astype(np.float32)
    total_tris += nt2
    print(f"PART {pkey}: full={len(idxs)} -> tris={nt2} verts={len(first)}")
    bpy.data.objects.remove(o2, do_unlink=True)


build_part("p0", part == 0, body_budget)
build_part("p1", part == 1, glass_budget)
pivots = []
for wi, w in enumerate(wheels):
    piv = np.array(w["p"], dtype=np.float32)
    pivots.append(piv)
    build_part(f"p{2 + wi}", part == 2 + wi, WHEEL_TRIS, rel_pivot=piv)
out_arrays["pivots"] = np.stack(pivots, axis=0)

# ground shift so lowest vertex (incl. wheels) is y = 0
min_y = 1e9
for k in range(6):
    pos = out_arrays[f"p{k}_pos"]
    if len(pos) == 0:
        continue
    off = out_arrays["pivots"][k - 2][1] if k >= 2 else 0.0
    min_y = min(min_y, float(pos[:, 1].min() + off))
shift = -min_y
for k in range(6):
    pos = out_arrays[f"p{k}_pos"]
    if k >= 2:
        out_arrays["pivots"][k - 2][1] += shift
    else:
        pos[:, 1] += shift
out_arrays["pivots"] = out_arrays["pivots"].astype(np.float32)
out_arrays["gmat_slots"] = slot_g
out_arrays["total_tris"] = np.array([total_tris], dtype=np.int32)
np.savez_compressed(out, **out_arrays)
print("SAVED", out, "tris", total_tris, "shift", round(shift, 3))
