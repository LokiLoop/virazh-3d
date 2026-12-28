# Procedural game-ready car generator for Blender 5.x (driven via rust-blender-mcp).
# Blender coords: +X left, front = -Y, +Z up. Exported GLB (Y-up): front = +Z, +X left.
# Run inside Blender:
#   ns = {'SPECS_FILE': '.../car_specs.py', 'BUILD_ALL': True}
#   exec(open('.../car_gen.py').read(), ns)

import bpy
import bmesh
import json
import math
import os
import time
import numpy as np

TAU = math.pi * 2.0


def srgb_hex(h):
    h = h.lstrip('#')
    c = [int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c)


def prof(keys, s):
    """Catmull-Rom spline through (s, value) keys (C1-smooth reflections)."""
    n = len(keys)
    if s <= keys[0][0]:
        return keys[0][1]
    if s >= keys[-1][0]:
        return keys[-1][1]
    for i in range(n - 1):
        s0, v0 = keys[i]
        s1, v1 = keys[i + 1]
        if s <= s1:
            h = max(s1 - s0, 1e-6)
            t = (s - s0) / h
            if i > 0:
                sp, vp = keys[i - 1]
                m0 = (v1 - vp) / max(s1 - sp, 1e-6)
            else:
                m0 = (v1 - v0) / h
            if i + 2 < n:
                sn, vn = keys[i + 2]
                m1 = (vn - v0) / max(sn - s0, 1e-6)
            else:
                m1 = (v1 - v0) / h
            t2 = t * t
            t3 = t2 * t
            return (2 * t3 - 3 * t2 + 1) * v0 + (t3 - 2 * t2 + t) * h * m0 + (-2 * t3 + 3 * t2) * v1 + (t3 - t2) * h * m1
    return keys[-1][1]


def smooth01(a, b, x):
    t = max(0.0, min(1.0, (x - a) / max(b - a, 1e-6)))
    return t * t * (3.0 - 2.0 * t)


def canopy_ratio(s, P):
    c0, cp, cr0, c1 = P['c0'], P['cp'], P['cr0'], P['c1']
    if s <= c0 or s >= c1:
        return 0.0
    if s < cp:
        t = (s - c0) / (cp - c0)
        return math.sin(t * math.pi * 0.5) ** 1.15
    if s <= cr0:
        return 1.0
    t = (s - cr0) / (c1 - cr0)
    return math.cos(t * math.pi * 0.5) ** P.get('rear_fall', 1.25)


def arch_t(P, s):
    """Wheel-arch bump factor for the side sill (0..1)."""
    y = (s - 0.5) * P['L']
    k = 0.0
    for ax_y, rr in ((P['axf'], P['wr_f'] + P['arch_gap']), (P['axr'], P['wr_r'] + P['arch_gap'])):
        dy = y - ax_y
        if abs(dy) < rr:
            k = max(k, (1.0 - (dy / rr) ** 2) ** 0.62)
    return k


def sill_z(P, s):
    y = (s - 0.5) * P['L']
    zs = P['sill']
    for ax_y, rr, wr in ((P['axf'], P['wr_f'] + P['arch_gap'], P['wr_f']), (P['axr'], P['wr_r'] + P['arch_gap'], P['wr_r'])):
        dy = y - ax_y
        if abs(dy) < rr:
            t = (1.0 - (dy / rr) ** 2) ** 0.62
            zs = max(zs, P['sill'] + (wr + rr - P['sill']) * t)
    return zs


def zbelt(P, s):
    return P['H'] * prof(P['zbelt_k'], s) + P.get('belt_add', 0.0)


def zfloor(P, s):
    return prof(P['zfloor_k'], s)


def canopy_h(P):
    mid = canopy_ratio((P['cp'] + P['cr0']) * 0.5, P)
    return P['H'] - zbelt(P, (P['cp'] + P['cr0']) * 0.5) * 1.0 / max(mid, 1e-3)


def ztop(P, s):
    cr = canopy_ratio(s, P)
    return zbelt(P, s) + canopy_h(P) * cr


def ypos(P, s):
    return (s - 0.5) * P['L']


N_ARC = 8
HALF_N = 9 + N_ARC
RING_N = 2 * HALF_N - 2


def half_section(P, s):
    w = 0.5 * P['W'] * prof(P['wkeys'], s)
    zfl = zfloor(P, s)
    zs = sill_z(P, s)
    zb = zbelt(P, s)
    zt = ztop(P, s)
    cr = canopy_ratio(s, P)
    zm = max(zs + 0.04, zfl + 0.45 * (max(zb, zs + 0.12) - zfl))
    if zb < zm + 0.06:
        zb = zm + 0.06
        zt = max(zt, zb)
    pts = [
        (0.0, zfl),
        (0.42 * w, zfl),
        (0.80 * w, zfl + 0.30 * (zs - zfl)),
        (w * 0.935, zs),
        (w * 0.985, zs + 0.32 * (zm - zs)),
        (w, zm),
        (w * 0.985, zm + 0.55 * (zb - zm)),
        (w * 0.95, zb - 0.035),
        (w * 0.905, zb),
    ]
    # upper arc: N_ARC points up to top center
    w9 = w * 0.905
    q_exp = 1.0 - 0.30 * cr
    for k in range(1, N_ARC + 1):
        t = k / N_ARC
        x = w9 * (1.0 - t ** 2.2) ** 0.55 if cr > 0.01 else w9 * math.cos(t * math.pi * 0.5) ** 0.86
        x = max(0.0, x)
        z = zb + (zt - zb) * (math.sin(t * math.pi * 0.5) ** q_exp)
        if k == N_ARC:
            x = 0.0
            z = zt
        pts.append((x, z))
    return pts


# ---------------------------------------------------------------------------
# Geometry container
# ---------------------------------------------------------------------------

class Part:
    def __init__(self, name):
        self.name = name
        self.v = []
        self.f = []
        self.fm = []

    def add(self, verts, faces, mat, smooth=True):
        o = len(self.v)
        self.v.extend([(float(p[0]), float(p[1]), float(p[2])) for p in verts])
        for fc in faces:
            self.f.append(tuple(o + i for i in fc))
            self.fm.append(mat)
        self.smooth = getattr(self, 'smooth', [])
        self.smooth.extend([smooth] * len(faces))

    def add_transformed(self, other, fn, reverse=False, mat_map=None):
        o = len(self.v)
        self.v.extend([fn(p) for p in other.v])
        for fc, m in zip(other.f, other.fm):
            idx = tuple(o + i for i in fc)
            if reverse:
                idx = tuple(reversed(idx))
            self.f.append(idx)
            self.fm.append(mat_map.get(m, m) if mat_map else m)
        self.smooth = getattr(self, 'smooth', [])
        self.smooth.extend(other.smooth)

    def box(self, c, size, mat, rot=None, smooth=False):
        hx, hy, hz = size[0] * 0.5, size[1] * 0.5, size[2] * 0.5
        pts = np.array([[-hx, -hy, -hz], [hx, -hy, -hz], [hx, hy, -hz], [-hx, hy, -hz],
                        [-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]], dtype=np.float64)
        if rot is not None:
            pts = pts @ np.asarray(rot).T
        pts = pts + np.asarray(c)
        faces = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
        self.add(pts, faces, mat, smooth)

    def tube(self, p0, p1, r0, r1, mat, sides=12, smooth=True, caps=True):
        p0 = np.asarray(p0, dtype=np.float64)
        p1 = np.asarray(p1, dtype=np.float64)
        ax = p1 - p0
        ln = np.linalg.norm(ax)
        if ln < 1e-7:
            return
        ax = ax / ln
        ref = np.array([0.0, 0.0, 1.0]) if abs(ax[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        u = np.cross(ax, ref)
        u /= np.linalg.norm(u)
        v = np.cross(ax, u)
        verts = []
        for base, r in ((p0, r0), (p1, r1)):
            for i in range(sides):
                a = i / sides * TAU
                verts.append(base + u * (math.cos(a) * r) + v * (math.sin(a) * r))
        faces = []
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((i, j, sides + j, sides + i))
        if caps:
            c0 = len(verts)
            verts.append(p0)
            c1 = len(verts)
            verts.append(p1)
            for i in range(sides):
                j = (i + 1) % sides
                faces.append((c0, j, i))
                faces.append((c1, sides + i, sides + j))
        self.add(verts, faces, mat, smooth)

    def lathe_x(self, profile, segs, mat, x_scale=1.0, smooth=True, center=(0.0, 0.0, 0.0)):
        """Revolve a closed (x, r) profile around the X axis."""
        cx, cy, cz = center
        n = len(profile)
        verts = []
        for i in range(segs):
            a = i / segs * TAU
            ca, sa = math.cos(a), math.sin(a)
            for (x, r) in profile:
                verts.append((cx + x * x_scale, cy + r * ca, cz + r * sa))
        faces = []
        for i in range(segs):
            i2 = (i + 1) % segs
            for j in range(n):
                j2 = (j + 1) % n
                faces.append((i * n + j, i2 * n + j, i2 * n + j2, i * n + j2))
        self.add(verts, faces, mat, smooth)


def ring_profile(profile, segs, mat):
    """Revolve closed (r, x) profile around X for wheels (local)."""
    return None


# ---------------------------------------------------------------------------
# Wheel
# ---------------------------------------------------------------------------

def build_wheel(R, W, rim_r, spokes, twin, rim_mat='rim'):
    w = Part('wheel')
    hw = W * 0.5
    r_side = rim_r + (R - rim_r) * 0.62
    # tire cross-section (x, r), closed loop
    tread = []
    for xf in (-0.72, -0.44, -0.38, -0.32, -0.26, 0.26, 0.32, 0.38, 0.44, 0.72):
        if xf in (-0.38, -0.32, 0.32, 0.38):
            tread.append((xf * hw, R - 0.010))
        else:
            tread.append((xf * hw, R))
    prof_t = [(-0.84 * hw, rim_r - 0.004), (-0.97 * hw, rim_r + 0.025 * (R - rim_r)),
              (-1.03 * hw, r_side), (-0.99 * hw, R - 0.045), (-0.84 * hw, R - 0.010)]
    prof_t += tread
    prof_t += [(0.84 * hw, R - 0.010), (0.99 * hw, R - 0.045), (1.03 * hw, r_side),
               (0.97 * hw, rim_r + 0.025 * (R - rim_r)), (0.84 * hw, rim_r - 0.004)]
    # close loop across inner barrel radius
    prof_t += [(0.72 * hw, rim_r - 0.02), (-0.72 * hw, rim_r - 0.02)]
    w.lathe_x(prof_t, 32, 'rubber')

    # rim barrel (closed thin ring) + outer lip
    barrel = [(-0.74 * hw, rim_r * 0.94), (-0.74 * hw, rim_r * 1.0), (0.86 * hw, rim_r * 1.0),
              (0.96 * hw, rim_r * 1.035), (0.96 * hw, rim_r * 0.94), (0.80 * hw, rim_r * 0.91),
              (-0.66 * hw, rim_r * 0.91)]
    w.lathe_x(barrel, 28, rim_mat)
    # face backing dish (rim dark)
    x_back = 0.46 * hw
    w.lathe_x([(x_back, 0.0), (x_back, rim_r * 0.915), (x_back - 0.04, rim_r * 0.915), (x_back - 0.04, 0.0)], 28, 'rimdark')
    # brake disc + hat
    w.tube((0.02, 0, 0), (0.10, 0, 0), 0.19, 0.19, 'brake', sides=24)
    w.tube((0.06, 0, 0), (0.34 * hw * 2, 0, 0), 0.075, 0.065, 'brake', sides=16)
    # hub + cap
    w.tube((0.72 * hw, 0, 0), (0.86 * hw, 0, 0), 0.068, 0.060, rim_mat, sides=16)
    w.tube((0.86 * hw, 0, 0), (0.90 * hw, 0, 0), 0.032, 0.028, 'chrome', sides=12)
    # lug nuts
    for i in range(5):
        a = i / 5 * TAU
        w.tube((0.84 * hw, math.cos(a) * 0.050, math.sin(a) * 0.050),
               (0.89 * hw, math.cos(a) * 0.050, math.sin(a) * 0.050), 0.011, 0.011, 'chrome', sides=6)
    # spokes: curved arms from hub to rim lip
    def add_arm(a, w_hub, w_rim, phase=0.0):
        r0, r1 = 0.052, rim_r * 0.945
        stations = [(r0, 0.84 * hw, w_hub), (0.5 * (r0 + r1), 0.76 * hw, 0.5 * (w_hub + w_rim) * 1.05),
                    (r1, 0.66 * hw, w_rim)]
        verts = []
        for r, x, wd in stations:
            ca, sa = math.cos(a + phase), math.sin(a + phase)
            tg = (-sa, ca)
            for (dx, dt) in ((-0.035, -wd), (-0.035, wd), (0.035, wd), (0.035, -wd)):
                verts.append((x + dx, ca * r + tg[0] * dt, sa * r + tg[1] * dt))
        faces = []
        for k in range(len(stations) - 1):
            b0, b1 = k * 4, (k + 1) * 4
            for q in range(4):
                q2 = (q + 1) % 4
                faces.append((b0 + q, b0 + q2, b1 + q2, b1 + q))
        faces.append((0, 3, 2, 1))
        last = (len(stations) - 1) * 4
        faces.append((last, last + 1, last + 2, last + 3))
        w.add(verts, faces, rim_mat, False)

    n = spokes
    if twin:
        for i in range(n):
            a = i / n * TAU
            add_arm(a, 0.040, 0.022, 0.10)
            add_arm(a, 0.040, 0.022, -0.10)
    else:
        for i in range(n):
            add_arm(i / n * TAU, 0.050, 0.028, 0.0)
    # brake caliper (accent)
    ang = math.radians(40.0)
    cx, cy, cz = 0.06, math.cos(ang) * 0.165, math.sin(ang) * 0.165
    rot = np.array([[1, 0, 0], [0, math.cos(ang), -math.sin(ang)], [0, math.sin(ang), math.cos(ang)]])
    w.box((cx, cy, cz), (0.075, 0.070, 0.095), 'caliper', rot=rot, smooth=False)
    return w


# ---------------------------------------------------------------------------
# Car body
# ---------------------------------------------------------------------------

def face_mat_for(s, k, P):
    c0, cp, cr0, c1 = P['c0'], P['cp'], P['cr0'], P['c1']
    w0, w1 = c0 + 0.02, cp - 0.015
    r0, r1 = cr0 + 0.02, c1 - 0.03
    gs0, gs1 = c0 + 0.085, cr0 + 0.040
    q0, q1 = cr0 + 0.060, r1 - 0.005
    stripe = P.get('stripe', 'none')
    if k <= 1:
        return 'plastic'
    top = HALF_N - 2
    # windshield / rear window wrap (upper arc faces), roof rail stays paint
    if k >= top - 3:
        if (w0 + 0.024 <= s <= w1) or (r0 + 0.024 <= s <= r1 and not P.get('louvers', 0)):
            return 'glass'
    # side windows (tumblehome faces between beltline and roof rail)
    if k in (top - 6, top - 5, top - 4):
        if (gs0 <= s <= gs1) or (q0 <= s <= q1):
            return 'glass'
    # stripes / liveries
    if stripe in ('dual', 'center') and k == top and not (
        (w0 + 0.024 <= s <= w1) or (r0 + 0.024 <= s <= r1 and not P.get('louvers', 0))
    ):
        return 'paint2'
    if stripe == 'side' and k == 7 and 0.10 <= s <= 0.92:
        return 'paint2'
    if stripe == 'hood' and k in (top - 2, top - 1, top) and s <= c0 - 0.02:
        return 'paint2'
    if stripe == 'side_side' and k == 7 and (0.10 <= s <= 0.30 or 0.72 <= s <= 0.92):
        return 'paint2'
    if P.get('accent_lower') and k in (2, 3) and 0.08 <= s <= 0.94:
        return 'carbon'
    return 'paint'


def build_body_mesh(b, P):
    M = P.get('stations', 92)
    rings = []
    for i in range(M + 1):
        s = i / M
        half = half_section(P, s)
        ring = [(x, z) for (x, z) in half] + [(-x, z) for (x, z) in reversed(half[1:-1])]
        rings.append((s, ring))
    R = RING_N
    verts = []
    for s, ring in rings:
        y = ypos(P, s)
        for x, z in ring:
            verts.append((x, y, z))
    faces = []
    fm = []
    for i in range(M):
        s_mid = (i + 0.5) / M
        for j in range(R):
            j2 = (j + 1) % R
            a = i * R + j
            b2 = (i + 1) * R + j
            c = (i + 1) * R + j2
            d = i * R + j2
            faces.append((a, b2, c, d))
            k = j if j < HALF_N - 1 else (RING_N - 1) - j
            fm.append(face_mat_for(s_mid, k, P))
    # caps: inset ring + fan
    def cap(idx, front=True):
        s = 0.0 if front else 1.0
        ring = rings[idx][1]
        ys = ypos(P, s)
        xs = [p[0] for p in ring]
        zs = [p[1] for p in ring]
        zlo, zhi = min(zs), max(zs)
        cx, cz = 0.0, (zlo * 0.40 + zhi * 0.60)
        rscale = 0.86 if front else 0.86
        dy = 0.055 if front else -0.030
        base = len(verts)
        for x, z in ring:
            verts.append((x * rscale + (1 - rscale) * cx, ys + dy, z * rscale + (1 - rscale) * cz))
        cidx = len(verts)
        verts.append((0.0, ys + dy * 1.3, cz))
        w0 = 0.5 * P['W']
        for j in range(R):
            j2 = (j + 1) % R
            a = idx * R + j
            b2 = idx * R + j2
            faces.append((a, base + j, base + j2, b2) if front else (a, b2, base + j2, base + j))
            zm = 0.5 * (zs[j] + zs[j2])
            xm = abs(0.5 * (xs[j] + xs[j2]))
            if front:
                low = zm < zlo + 0.42 * (zhi - zlo) and xm < w0 * 0.70
                side_vent = zm < zlo + 0.50 * (zhi - zlo) and xm > w0 * 0.46
                fm.append('plastic' if (low or side_vent) else ('paint' if zm > zlo + 0.1 else 'carbon'))
            else:
                fm.append('carbon' if zm < zlo + 0.55 * (zhi - zlo) else 'paint')
            faces.append((base + j, cidx, base + j2) if front else (base + j, base + j2, cidx))
            if front:
                inner_low = cz < zlo + 0.40 * (zhi - zlo)
                fm.append('plastic' if inner_low else 'paint')
            else:
                fm.append('carbon')
    cap(0, True)
    cap(M, False)
    o = len(b.v)
    b.v.extend(verts)
    for fc, m in zip(faces, fm):
        b.f.append(tuple(o + i for i in fc))
        b.fm.append(m)
    b.smooth = getattr(b, 'smooth', [])
    b.smooth.extend([True] * len(faces))


# ---------------------------------------------------------------------------
# Detail parts
# ---------------------------------------------------------------------------

def build_details(b, P, wparts):
    L, W, H = P['L'], P['W'], P['H']
    axf, axr = P['axf'], P['axr']
    wr_f, wr_r = P['wr_f'], P['wr_r']
    ww_f, ww_r = P['ww_f'], P['ww_r']
    rim_r = P['rim_r']

    def surf(s, side, frac=0.905, lift=0.0):
        w = 0.5 * W * prof(P['wkeys'], s)
        return (side * w * frac, ypos(P, s), zbelt(P, s) + lift)

    def top(s, xfrac=0.0, lift=0.0):
        w = 0.5 * W * prof(P['wkeys'], s)
        cr = canopy_ratio(s, P)
        q = 1.0 - 0.30 * cr
        # invert z(t) for a given |x|/w9: approximate using t from x
        w9 = w * 0.905
        if w9 < 1e-4:
            return (0.0, ypos(P, s), ztop(P, s) + lift)
        xr = abs(xfrac) / 0.905  # fraction of w
        # x/w9 = (1-t^2.2)^0.55 -> t = (1-(xr)^(1/0.55))^(1/2.2)
        xr = max(0.0, min(0.999, xr))
        if cr > 0.01:
            t = (1.0 - xr ** (1.0 / 0.55)) ** (1.0 / 2.2)
        else:
            t = 1.0 - (2.0 / math.pi) * math.acos(min(1.0, xr ** (1.0 / 0.86))) if xr > 0 else 1.0
        t = max(0.0, min(1.0, t))
        z = zbelt(P, s) + (ztop(P, s) - zbelt(P, s)) * (math.sin(t * math.pi * 0.5) ** q)
        return (xfrac, ypos(P, s), z + lift)

    def side_x(s, z, side):
        w = 0.5 * W * prof(P['wkeys'], s)
        return side * w * 0.985

    # ---- underbody floor plate + wheel well liners
    zfl0 = zfloor(P, 0.5)
    b.box((0.0, 0.0, zfl0 + 0.005), (0.62 * W * 0.5 * 2 * 0.5, L * 0.86, 0.018), 'plastic', smooth=False)
    for ax_y, wr, ww, side in ((axf, wr_f, ww_f, 1), (axf, wr_f, ww_f, -1), (axr, wr_r, ww_r, 1), (axr, wr_r, ww_r, -1)):
        rr = wr + P['arch_gap']
        r_well = rr - 0.01
        prof_arc = []
        for i in range(13):
            a = math.pi * i / 12.0  # 0..pi over the top
            prof_arc.append((ax_y + math.cos(a) * r_well, wr + math.sin(a) * r_well))
        prof_arc.append((ax_y - r_well, wr - 0.02))
        prof_arc.append((ax_y + r_well, wr - 0.02))
        x0 = side * (0.5 * W * 0.80)
        # liner as thin shell strip (two sides via box-like offset)
        for off, sgn in ((P['arch_gap'] - 0.012, 1), (P['arch_gap'] - 0.030, -1)):
            # inner arc strip at x from inside to a bit outside wheel
            pass
        # simple dark half-cylinder shell: lathe-like strip facing outer wheel
        segs = 12
        xi = side * (P['W'] * 0.5 * 0.62)
        xo = side * (P['W'] * 0.5 * 0.84 + 0.02)
        verts = []
        for i in range(segs + 1):
            a = math.pi * i / segs
            yy = ax_y + math.cos(a) * r_well
            zz = wr + math.sin(a) * r_well
            verts.append((xi, yy, zz))
            verts.append((xo, yy, zz))
        faces = []
        for i in range(segs):
            faces.append((i * 2, i * 2 + 1, i * 2 + 3, i * 2 + 2))
        b.add(verts, faces, 'plastic', True)

    # ---- front splitter + canards
    if P.get('splitter', True):
        s0 = 0.0
        wfront = 0.5 * W * prof(P['wkeys'], 0.0)
        yf = -L * 0.5 - P.get('splitter_out', 0.11)
        zsp = zfloor(P, 0.0) + 0.012
        # plate as trapezoid box built manually
        xs_f = min(wfront + 0.16, 0.5 * W * 0.90)
        xs_b = 0.5 * W * 0.86
        yb = ypos(P, 0.085)
        th = 0.016
        top_v = [(-xs_f, yf, zsp + th), (xs_f, yf, zsp + th), (xs_b, yb, zsp + th), (-xs_b, yb, zsp + th)]
        bot_v = [(x, y, z - th) for (x, y, z) in top_v]
        verts = top_v + bot_v
        faces = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]
        b.add(verts, faces, 'carbon', False)
        if P.get('canards', False):
            for side in (-1, 1):
                for k in range(2):
                    yy = ypos(P, 0.045 + k * 0.035)
                    zz = zfloor(P, 0.05) + 0.10 + k * 0.075
                    xx = side * (0.5 * W * prof(P['wkeys'], 0.05 + k * 0.02) * 0.96)
                    rotz = np.array([[math.cos(side * 0.25), 0, -math.sin(side * 0.25)], [0, 1, 0], [math.sin(side * 0.25), 0, math.cos(side * 0.25)]])
                    b.box((xx, yy, zz), (0.12, 0.16, 0.018), 'carbon', rot=rotz, smooth=False)

    # ---- side skirts
    for side in (-1, 1):
        s_a, s_b = 0.265, 0.725
        ya, yb = ypos(P, s_a), ypos(P, s_b)
        xs = side * (0.5 * W * 0.96)
        zk = P['sill'] - 0.02
        b.box((xs, 0.5 * (ya + yb), zk), (0.075, yb - ya, 0.075), 'carbon', smooth=False)
        # silver/carbon blade kick-up

    # ---- rear diffuser
    s_d = 0.875
    yd0, yd1 = ypos(P, s_d), L * 0.5 + 0.04
    zd0, zd1 = zfloor(P, 0.95) + 0.02, zfloor(P, 0.95) + 0.13
    wd = 0.5 * W * prof(P['wkeys'], 0.96) * 0.84
    verts = [(-wd, yd0, zd0), (wd, yd0, zd0), (wd * 0.95, yd1, zd1), (-wd * 0.95, yd1, zd1),
             (-wd, yd0, zd0 + 0.025), (wd, yd0, zd0 + 0.025), (wd * 0.95, yd1, zd1 + 0.025), (-wd * 0.95, yd1, zd1 + 0.025)]
    faces = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    b.add(verts, faces, 'carbon', False)
    nfins = P.get('diffuser_fins', 5)
    for i in range(nfins):
        xf = -wd * 0.86 + (2 * wd * 0.86) * i / max(1, nfins - 1)
        b.box((xf, 0.5 * (yd0 + yd1), 0.5 * (zd0 + zd1) + 0.055), (0.022, yd1 - yd0, 0.18 + 0.04), 'carbon', smooth=False)

    # ---- rear wing
    wing = P.get('wing', 'none')
    deck_z = ztop(P, 0.93)
    deck_y = ypos(P, 0.93)
    if wing in ('swan', 'pedestal', 'gt'):
        span = P.get('wing_span', 0.9) * W
        chord = P.get('wing_chord', 0.34)
        wz = deck_z + P.get('wing_h', 0.26)
        wy = ypos(P, P.get('wing_s', 0.955))
        aoa = math.radians(P.get('wing_aoa', 9.0))
        thick = 0.045
        # airfoil extrusion along X with slight gull-wing curve
        nseg = 14
        nprof = 12
        verts = []
        for ix in range(nseg + 1):
            u = ix / nseg
            x = (u - 0.5) * span
            droop = -0.035 * (abs(2 * u - 1) ** 2.2)
            for ip in range(nprof):
                th = ip / nprof * TAU
                # inverted-camber airfoil-ish ellipse
                cy = 0.5 * chord * math.cos(th)
                cz = 0.5 * thick * math.sin(th) * (1.0 - 0.15 * math.cos(th))
                # pitch (nose down for downforce: leading edge lower)
                ly = cy * math.cos(aoa) + cz * math.sin(aoa)
                lz = -cy * math.sin(aoa) + cz * math.cos(aoa)
                verts.append((x, wy + ly, wz + lz + droop))
        faces = []
        for ix in range(nseg):
            for ip in range(nprof):
                ip2 = (ip + 1) % nprof
                a = ix * nprof + ip
                b2 = (ix + 1) * nprof + ip
                faces.append((a, b2, (ix + 1) * nprof + ip2, ix * nprof + ip2))
        # end caps
        verts.append((0, wy, wz))
        c0 = len(verts) - 1
        verts.append((0, wy, wz))
        c1 = len(verts) - 1
        faces.append(tuple([c0] + [nseg * nprof + ip for ip in range(nprof)][::-1]))
        faces.append(tuple([c1] + [ip for ip in range(nprof)]))
        b.add(verts, faces, P.get('wing_mat', 'carbon'), True)
        # endplates
        for side in (-1, 1):
            ex = side * span * 0.5
            b.box((ex, wy, wz - 0.005), (0.028, chord * 1.34, 0.25), 'carbon', smooth=False)
        # struts
        if wing == 'swan':
            for xf in (-0.30, 0.30):
                xs = xf * span * 0.5
                p0 = (xs, wy - chord * 0.15, deck_z - 0.02)
                p1 = (xs, wy - chord * 0.35, wz + 0.04)
                p2 = (xs, wy + chord * 0.05, wz + 0.02)
                b.tube(p0, p1, 0.030, 0.026, 'carbon', sides=10, caps=True)
                b.tube(p1, p2, 0.026, 0.024, 'carbon', sides=10, caps=True)
        else:
            for xf in (-0.34, 0.34):
                xs = xf * span * 0.5
                b.box((xs, wy, wz - 0.5 * (wz - deck_z) - 0.01), (0.024, chord * 0.55, wz - deck_z + 0.02), 'carbon',
                      rot=np.array([[1, 0, 0], [0, math.cos(-0.25), -math.sin(-0.25)], [0, math.sin(-0.25), math.cos(-0.25)]]), smooth=False)
    elif wing == 'duck':
        s = 0.965
        w = 0.5 * W * prof(P['wkeys'], s) * 0.80
        b.box((0, ypos(P, s) + 0.03, ztop(P, s) + 0.035), (2 * w, 0.16, 0.035), 'paint', smooth=False,
              rot=np.array([[1, 0, 0], [0, math.cos(-0.22), -math.sin(-0.22)], [0, math.sin(-0.22), math.cos(-0.22)]]))

    # ---- mirrors
    for side in (-1, 1):
        s = P['c0'] + 0.085
        wx = 0.5 * W * prof(P['wkeys'], s) * 0.90
        y = ypos(P, s)
        zb = zbelt(P, s)
        px = side * (wx + 0.105)
        pz = zb + 0.095
        b.tube((side * wx, y, zb + 0.035), (px, y - 0.02, pz), 0.020, 0.017, 'carbon', sides=8)
        b.box((px + side * 0.06, y - 0.02, pz + 0.012), (0.175, 0.095, 0.075), 'paint', smooth=True)
        b.box((px + side * 0.06, y - 0.072, pz + 0.012), (0.135, 0.008, 0.052), 'glass', smooth=False)

    # ---- headlights: slim DRL blades following the nose
    for side in (-1, 1):
        for k, (s_h, zoff) in enumerate(((0.045, -0.01), (0.075, 0.0))):
            w = 0.5 * W * prof(P['wkeys'], s_h)
            cx = side * w * (0.72 if k == 0 else 0.62)
            cy = ypos(P, s_h) + 0.02
            cz = zbelt(P, s_h) - 0.03 + zoff
            yaw = side * 0.32
            rot = np.array([[math.cos(yaw), 0, -math.sin(yaw)], [0, 1, 0], [math.sin(yaw), 0, math.cos(yaw)]])
            mat = 'emit_w' if P.get('drl', True) else 'chrome'
            b.box((cx, cy - 0.075, cz - 0.010), (0.30, 0.085, 0.046), 'plastic', rot=rot, smooth=False)
            b.box((cx, cy - 0.098, cz + 0.004), (0.235, 0.052, 0.018), mat, rot=rot, smooth=False)
            b.box((cx + side * 0.075, cy - 0.070, cz + 0.012), (0.085, 0.040, 0.020), mat, rot=rot, smooth=False)

    # ---- taillights: full-width LED bar + corner clusters
    s_t = 0.993
    y_t = L * 0.5 + 0.012
    z_t = zbelt(P, 0.96) - 0.075
    w_t = 0.5 * W * prof(P['wkeys'], 0.99) * 0.78
    b.box((0, y_t, z_t), (2 * w_t, 0.028, 0.040), 'emit_r', smooth=False)
    for side in (-1, 1):
        b.box((side * w_t * 0.93, y_t - 0.005, z_t + 0.055), (0.10, 0.03, 0.14), 'emit_r', smooth=False)
        b.box((side * w_t * 0.78, y_t - 0.005, z_t - 0.045), (0.20, 0.028, 0.022), 'emit_r', smooth=False)
    if P.get('rear_grille', True):
        b.box((0, y_t - 0.05, z_t - 0.16), (2 * w_t * 0.78, 0.06, 0.15), 'plastic', smooth=False)

    # ---- exhausts
    ne = P.get('exhausts', 2)
    if ne == 4:
        exs = [(-0.46, 0.0), (-0.38, 0.0), (0.38, 0.0), (0.46, 0.0)]
        y_e = L * 0.5 - 0.01
        z_e = 0.205
    else:
        exs = [(-0.30, 0.0), (0.30, 0.0)]
        y_e = L * 0.5 - 0.005
        z_e = 0.215
    for xf, _ in exs:
        cx = xf * W
        b.tube((cx, y_e - 0.10, z_e), (cx, y_e + 0.035, z_e), 0.050, 0.056, 'chrome', sides=14)
        b.tube((cx, y_e - 0.10, z_e), (cx, y_e + 0.040, z_e), 0.040, 0.046, 'plastic', sides=12, caps=True)

    # ---- side intakes (behind doors, ahead of rear wheels)
    if P.get('side_intake', True):
        for side in (-1, 1):
            s = P.get('intake_s', 0.655)
            w = 0.5 * W * prof(P['wkeys'], s)
            y = ypos(P, s)
            zc = zfloor(P, s) + 0.42 * (zbelt(P, s) - zfloor(P, s))
            b.box((side * (w * 0.965), y, zc), (0.055, 0.26, 0.18), 'carbon', smooth=False)
            b.box((side * (w * 0.985), y - 0.015, zc), (0.03, 0.20, 0.13), 'plastic', smooth=False)

    # ---- hood vents
    if P.get('hood_vents', 1) > 0:
        for side in (-1, 1):
            for k in range(P.get('hood_vents', 1)):
                s = 0.13 + 0.045 * k
                xf = side * (0.34 - 0.06 * k) * 0.5 * W
                p = top(s, xf / (0.5 * W * prof(P['wkeys'], s)))
                rot = np.array([[1, 0, 0], [0, math.cos(0.11), -math.sin(0.11)], [0, math.sin(0.11), math.cos(0.11)]])
                b.box((p[0], p[1], p[2] + 0.006), (0.19, 0.085, 0.016), 'carbon', rot=rot, smooth=False)
                b.box((p[0], p[1], p[2] + 0.012), (0.145, 0.045, 0.016), 'plastic', rot=rot, smooth=False)

    # ---- roof scoop
    if P.get('roof_scoop', False):
        s = P['cp'] + 0.045
        wtop = 0.5 * W * prof(P['wkeys'], s) * 0.20
        b.box((0, ypos(P, s), ztop(P, s) + 0.030), (max(0.20, wtop * 2.0), 0.30, 0.055), 'paint', smooth=True)
        b.box((0, ypos(P, s) - 0.145, ztop(P, s) + 0.034), (max(0.16, wtop * 1.7), 0.04, 0.034), 'plastic', smooth=False)

    # ---- engine louvres on rear deck / window
    if P.get('louvers', 0) > 0:
        n = P['louvers']
        for k in range(n):
            s = P['cr0'] + 0.025 + (P['c1'] - P['cr0'] - 0.06) * k / max(1, n - 1)
            p = top(s, 0.0)
            tumble = 0.5 * W * prof(P['wkeys'], s) * 0.30
            rot = np.array([[1, 0, 0], [0, math.cos(0.18), -math.sin(0.18)], [0, math.sin(0.18), math.cos(0.18)]])
            b.box((0, p[1], p[2] + 0.014), (tumble * 1.5, 0.030, 0.014), 'carbon', rot=rot, smooth=False)

    # ---- front bumper corner air intakes
    for side in (-1, 1):
        w = 0.5 * W * prof(P['wkeys'], 0.03)
        b.box((side * w * 0.62, ypos(P, 0.02) + 0.01, zbelt(P, 0.03) - 0.22), (w * 0.36, 0.06, 0.14), 'plastic',
              smooth=False, rot=np.array([[math.cos(side * 0.25), 0, -math.sin(side * 0.25)], [0, 1, 0], [math.sin(side * 0.25), 0, math.cos(side * 0.25)]]))

    # ---- roof antenna fin
    if P.get('fin', True):
        s = 0.985
        p = top(s, 0.0)
        b.box((0, ypos(P, 0.95), ztop(P, 0.93) + 0.028), (0.018, 0.13, 0.05), 'paint', smooth=False)


# ---------------------------------------------------------------------------
# Blender material / object glue
# ---------------------------------------------------------------------------

def make_material(name, P):
    m = bpy.data.materials.get(name)
    if m is not None:
        bpy.data.materials.remove(m)
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes.get('Principled BSDF')
    def set_in(k, v):
        if k in bsdf.inputs:
            bsdf.inputs[k].default_value = v
    paint = P['paint']
    accent = P['accent']
    rim = P.get('rim', (0.55, 0.57, 0.6))
    caliper = P.get('caliper', accent)
    table = {
        'paint': ((*paint, 1.0), 0.55, 0.24, None),
        'paint2': ((*accent, 1.0), 0.50, 0.25, None),
        'carbon': ((0.020, 0.021, 0.026, 1.0), 0.30, 0.33, None),
        'plastic': ((0.014, 0.014, 0.017, 1.0), 0.0, 0.74, None),
        'glass': ((0.010, 0.014, 0.020, 1.0), 0.0, 0.06, None),
        'chrome': ((0.78, 0.80, 0.84, 1.0), 1.0, 0.09, None),
        'rubber': ((0.011, 0.011, 0.012, 1.0), 0.0, 0.90, None),
        'rim': ((*rim, 1.0), 0.95, 0.22, None),
        'rimdark': ((0.028, 0.028, 0.032, 1.0), 0.85, 0.36, None),
        'brake': ((0.26, 0.26, 0.28, 1.0), 0.90, 0.38, None),
        'caliper': ((*caliper, 1.0), 0.30, 0.32, None),
        'emit_w': ((1.0, 0.96, 0.86, 1.0), 0.0, 0.3, (1.0, 0.96, 0.86)),
        'emit_r': ((1.0, 0.03, 0.03, 1.0), 0.0, 0.3, (1.0, 0.03, 0.03)),
        'emit_a': ((1.0, 0.42, 0.04, 1.0), 0.0, 0.3, (1.0, 0.42, 0.04)),
    }
    col, metal, rough, emit = table[name]
    set_in('Base Color', col)
    set_in('Metallic', metal)
    set_in('Roughness', rough)
    if emit is not None:
        set_in('Emission Color', (*emit, 1.0))
        set_in('Emission Strength', 1.0)
    if name in ('paint', 'paint2'):
        set_in('Coat Weight', 1.0)
        set_in('Coat Roughness', 0.04)
    m.diffuse_color = col
    return m


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def create_object(part, location=(0, 0, 0)):
    me = bpy.data.meshes.new(part.name)
    me.from_pydata(part.v, [], part.f)
    me.update()
    mats = []
    mi = {}
    for name in part.fm:
        if name not in mi:
            mi[name] = len(mats)
            mats.append(name)
    for name in mats:
        me.materials.append(bpy.data.materials[name])
    for poly, name in zip(me.polygons, part.fm):
        poly.material_index = mi[name]
        poly.use_smooth = True if getattr(part, 'smooth', None) is None else part.smooth[me.polygons[poly.index].index if False else 0] if False else True
    # set smooth per polygon using stored list
    sm = getattr(part, 'smooth', [])
    for i, poly in enumerate(me.polygons):
        poly.use_smooth = bool(sm[i]) if i < len(sm) else True
    # consistent outward normals
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.update()
    ob = bpy.data.objects.new(part.name, me)
    ob.location = location
    bpy.context.scene.collection.objects.link(ob)
    return ob


def build_car(car):
    reset_scene()
    P = car['spec']
    slug = car['slug']
    # materials
    order = ['paint', 'paint2', 'carbon', 'plastic', 'glass', 'chrome', 'rubber', 'rim', 'rimdark', 'brake', 'caliper', 'emit_w', 'emit_r', 'emit_a']
    mats = {n: make_material(n, P) for n in order}
    for n in order:
        bpy.context.scene.collection.objects.link  # no-op
        # materials must be referenced; append later to mesh

    body = Part(slug + '_body')
    build_body_mesh(body, P)
    build_details(body, P, None)
    # wheels
    wfl = build_wheel(P['wr_f'], P['ww_f'], P['rim_r'], P['spokes'], P['twin'])
    wrl = build_wheel(P['wr_r'], P['ww_r'], P['rim_r'] + P.get('rear_rim_d', 0.0), P['spokes'], P['twin'])
    # mirror for right side wheels: rotate 180 about Z (x->-x, y->-y) keeps outward face at -X
    def rot180(p):
        return (-p[0], -p[1], p[2])
    wfr = Part(slug + '_wheel_fr')
    wfr.add_transformed(wfl, rot180, reverse=False)
    wrr = Part(slug + '_wheel_rr')
    wrr.add_transformed(wrl, rot180, reverse=False)
    wfl.name = slug + '_wheel_fl'
    wrl.name = slug + '_wheel_rl'

    ax_f_y = ypos(P, 0.5) + P['axf']
    ax_r_y = ypos(P, 0.5) + P['axr']
    track_f = P.get('track_f', 0.5 * P['W'] - P['ww_f'] * 0.5 - 0.02)
    track_r = P.get('track_r', 0.5 * P['W'] - P['ww_r'] * 0.5 - 0.02)

    # create objects: materials need to exist in bpy.data first
    all_mats = {}
    for part in (body, wfl, wfr, wrl, wrr):
        for n in set(part.fm):
            if n not in all_mats:
                all_mats[n] = make_material(n, P)
    def mk(part, loc=(0, 0, 0)):
        me = bpy.data.meshes.new(part.name)
        me.from_pydata(part.v, [], part.f)
        me.update()
        names = []
        idx = {}
        for n in part.fm:
            if n not in idx:
                idx[n] = len(names)
                names.append(n)
        for n in names:
            me.materials.append(all_mats[n])
        sm = getattr(part, 'smooth', [])
        for i, poly in enumerate(me.polygons):
            poly.material_index = idx[part.fm[i]]
            poly.use_smooth = bool(sm[i]) if i < len(sm) else True
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
        me.update()
        ob = bpy.data.objects.new(part.name, me)
        ob.location = loc
        bpy.context.scene.collection.objects.link(ob)
        return ob

    objs = [mk(body)]
    objs.append(mk(wfl, (track_f, ax_f_y, P['wr_f'])))
    objs.append(mk(wfr, (-track_f, ax_f_y, P['wr_f'])))
    objs.append(mk(wrl, (track_r, ax_r_y, P['wr_r'])))
    objs.append(mk(wrr, (-track_r, ax_r_y, P['wr_r'])))
    bpy.context.view_layer.update()
    # export
    out = car['out']
    os.makedirs(os.path.dirname(out), exist_ok=True)
    bpy.ops.object.select_all(action='DESELECT')
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.export_scene.gltf(filepath=out, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_materials='EXPORT', export_texcoords=True,
                              export_normals=True, export_vertex_color='NONE', export_cameras=False, export_lights=False)
    tris = sum(len(o.data.loop_triangles) if o.data.loop_triangles else 0 for o in objs)
    for o in objs:
        o.data.calc_loop_triangles()
    tris = sum(len(o.data.loop_triangles) for o in objs)
    return {'tris': tris, 'objs': [o.name for o in objs]}


def render_preview(path, res=(960, 540), samples=24):
    scene = bpy.context.scene
    # ground
    bpy.ops.mesh.primitive_plane_add(size=60, location=(0, 0, 0))
    gp = bpy.context.active_object
    gm = bpy.data.materials.new('ground')
    gm.use_nodes = True
    gm.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = (0.08, 0.085, 0.095, 1)
    gm.node_tree.nodes['Principled BSDF'].inputs['Roughness'].default_value = 0.32
    gp.data.materials.append(gm)
    # world
    w = bpy.data.worlds.new('W')
    w.use_nodes = True
    w.node_tree.nodes['Background'].inputs['Color'].default_value = (0.03, 0.035, 0.05, 1)
    w.node_tree.nodes['Background'].inputs['Strength'].default_value = 0.6
    scene.world = w
    # lights
    def area(loc, rot, energy, size, color=(1, 1, 1)):
        ld = bpy.data.lights.new('L', 'AREA')
        ld.energy = energy
        ld.size = size
        ld.color = color
        lo = bpy.data.objects.new('L', ld)
        lo.location = loc
        lo.rotation_euler = rot
        scene.collection.objects.link(lo)
    area((4, -5, 5), (math.radians(45), 0, math.radians(40)), 1600, 5, (1.0, 0.96, 0.9))
    area((-6, -2, 3), (math.radians(62), 0, math.radians(-70)), 900, 4, (0.75, 0.85, 1.0))
    area((0, 6, 4), (math.radians(-55), 0, 0), 1400, 4, (1.0, 0.85, 0.75))
    cam_d = bpy.data.cameras.new('Cam')
    cam_d.lens = 55
    cam = bpy.data.objects.new('Cam', cam_d)
    scene.collection.objects.link(cam)
    scene.camera = cam
    eye = np.array([5.6, -6.8, 2.5])
    tgt = np.array([0.0, 0.0, 0.55])
    cam.location = eye
    d = tgt - eye
    cam.rotation_euler = (math.atan2(math.hypot(d[0], d[1]), -d[2]), 0, math.atan2(-d[0], d[1]) + math.pi)
    # simpler: use track-to via constraint
    cam.rotation_euler = (0, 0, 0)
    con = cam.constraints.new('TRACK_TO')
    con.target = None
    # create empty target
    emp = bpy.data.objects.new('Tgt', None)
    emp.location = tgt
    scene.collection.objects.link(emp)
    con.target = emp
    con.track_axis = 'TRACK_NEGATIVE_Z'
    con.up_axis = 'UP_Y'
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = res
    scene.render.film_transparent = False
    scene.view_settings.view_transform = 'AgX' if 'AgX' in [i.identifier for i in scene.view_settings.bl_rna.properties['view_transform'].enum_items] else 'Filmic'
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def run():
    specs_path = globals().get('SPECS_FILE')
    ns = {}
    exec(open(specs_path).read(), ns)
    cars = ns['CARS']
    only = globals().get('ONLY')
    do_preview = globals().get('PREVIEW', None)
    stats = []
    for car in cars:
        if only and car['slug'] not in only:
            continue
        t0 = time.time()
        st = build_car(car)
        st['slug'] = car['slug']
        st['sec'] = round(time.time() - t0, 2)
        stats.append(st)
        print('BUILT', st)
        previews = globals().get('PREVIEWS') or {}
        if do_preview == car['slug']:
            render_preview(globals().get('PREVIEW_OUT', '/tmp/opencode/car-preview.png'))
        elif car['slug'] in previews:
            render_preview(previews[car['slug']], samples=16)
    out_stats = globals().get('STATS_OUT')
    if out_stats:
        json.dump(stats, open(out_stats, 'w'), indent=1)
    return stats


if 'SPECS_FILE' in globals():
    run()
