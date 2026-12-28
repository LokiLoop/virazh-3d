# Resolved Blender car specs for ВИРАЖ 3D (read by scripts/blender/car_gen.py inside Blender).
OUT_DIR = "/home/andrey/virazh3d/assets/blender-cars"

def _hx(h):
    h = h.lstrip('#')
    c = [int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c)

ARCH = {
    'hyper': dict(
        L=4.70, W=2.10, H=1.16, H0=1.16,
        wkeys=[(0, 0.68), (0.035, 0.84), (0.11, 0.965), (0.20, 1.0), (0.33, 0.955), (0.46, 0.90),
               (0.58, 0.925), (0.70, 0.985), (0.83, 1.0), (0.93, 0.955), (1.0, 0.86)],
        zbelt_k=[(0, 0.345), (0.05, 0.455), (0.13, 0.575), (0.22, 0.555), (0.34, 0.545), (0.46, 0.565),
                 (0.60, 0.60), (0.74, 0.63), (0.86, 0.62), (0.96, 0.575), (1.0, 0.53)],
        zfloor_k=[(0, 0.115), (0.08, 0.10), (0.3, 0.095), (0.7, 0.095), (0.9, 0.12), (1, 0.185)],
        c0=0.295, cp=0.445, cr0=0.515, c1=0.665, rear_fall=1.25,
        axf_f=0.195, axr_f=0.805, wr_f=0.345, wr_r=0.375, ww_f=0.29, ww_r=0.34, rim_r=0.255,
        spokes=5, twin=True, sill=0.135, arch_gap=0.055,
        wing='duck', wing_h=0.24, splitter=True, canards=False, hood_vents=1, roof_scoop=False,
        louvers=0, side_intake=True, exhausts=2, diffuser_fins=5, fin=True,
    ),
    'gt3': dict(
        L=4.69, W=2.08, H=1.27, H0=1.27,
        wkeys=[(0, 0.74), (0.04, 0.88), (0.12, 0.98), (0.20, 1.0), (0.33, 0.96), (0.46, 0.92),
               (0.58, 0.94), (0.70, 0.99), (0.84, 1.0), (0.94, 0.97), (1.0, 0.90)],
        zbelt_k=[(0, 0.36), (0.05, 0.47), (0.13, 0.55), (0.22, 0.52), (0.34, 0.52), (0.46, 0.55),
                 (0.60, 0.59), (0.74, 0.63), (0.86, 0.64), (0.96, 0.60), (1.0, 0.54)],
        zfloor_k=[(0, 0.11), (0.08, 0.095), (0.3, 0.085), (0.7, 0.085), (0.9, 0.10), (1, 0.15)],
        c0=0.31, cp=0.46, cr0=0.56, c1=0.70, rear_fall=1.2,
        axf_f=0.20, axr_f=0.80, wr_f=0.345, wr_r=0.36, ww_f=0.30, ww_r=0.34, rim_r=0.255,
        spokes=10, twin=False, sill=0.11, arch_gap=0.05,
        wing='swan', wing_h=0.30, wing_span=0.94, wing_chord=0.33, wing_aoa=10.0, splitter=True, canards=True,
        hood_vents=2, roof_scoop=True, louvers=4, side_intake=True, exhausts=2, diffuser_fins=6, fin=True,
    ),
    'muscle': dict(
        L=4.85, W=1.98, H=1.38, H0=1.38,
        wkeys=[(0, 0.78), (0.05, 0.90), (0.13, 0.985), (0.22, 1.0), (0.35, 0.97), (0.48, 0.94),
               (0.60, 0.945), (0.72, 0.98), (0.84, 1.0), (0.94, 0.96), (1.0, 0.88)],
        zbelt_k=[(0, 0.42), (0.05, 0.55), (0.14, 0.63), (0.24, 0.59), (0.36, 0.585), (0.50, 0.585),
                 (0.62, 0.60), (0.76, 0.64), (0.88, 0.64), (0.96, 0.60), (1.0, 0.54)],
        zfloor_k=[(0, 0.17), (0.08, 0.15), (0.3, 0.14), (0.7, 0.14), (0.9, 0.16), (1, 0.22)],
        c0=0.355, cp=0.515, cr0=0.60, c1=0.755, rear_fall=1.15,
        axf_f=0.19, axr_f=0.79, wr_f=0.355, wr_r=0.365, ww_f=0.28, ww_r=0.31, rim_r=0.245,
        spokes=5, twin=False, sill=0.165, arch_gap=0.06,
        wing='duck', wing_h=0.20, splitter=True, canards=False, hood_vents=1, roof_scoop=False,
        louvers=0, side_intake=False, exhausts=2, diffuser_fins=4, fin=True,
    ),
    'sport': dict(
        L=4.50, W=1.96, H=1.28, H0=1.28,
        wkeys=[(0, 0.72), (0.04, 0.87), (0.12, 0.975), (0.21, 1.0), (0.34, 0.96), (0.47, 0.915),
               (0.59, 0.935), (0.71, 0.985), (0.84, 1.0), (0.94, 0.955), (1.0, 0.87)],
        zbelt_k=[(0, 0.39), (0.05, 0.51), (0.13, 0.59), (0.23, 0.555), (0.35, 0.55), (0.48, 0.56),
                 (0.62, 0.59), (0.76, 0.62), (0.87, 0.62), (0.96, 0.58), (1.0, 0.52)],
        zfloor_k=[(0, 0.14), (0.08, 0.12), (0.3, 0.11), (0.7, 0.11), (0.9, 0.13), (1, 0.18)],
        c0=0.33, cp=0.475, cr0=0.545, c1=0.71, rear_fall=1.22,
        axf_f=0.19, axr_f=0.80, wr_f=0.34, wr_r=0.355, ww_f=0.27, ww_r=0.30, rim_r=0.24,
        spokes=7, twin=False, sill=0.14, arch_gap=0.055,
        wing='duck', wing_h=0.19, splitter=True, canards=False, hood_vents=1, roof_scoop=False,
        louvers=0, side_intake=True, exhausts=2, diffuser_fins=4, fin=True,
    ),
    'suv': dict(
        L=5.02, W=2.06, H=1.64, H0=1.64,
        wkeys=[(0, 0.80), (0.05, 0.92), (0.13, 0.99), (0.22, 1.0), (0.36, 0.975), (0.50, 0.955),
               (0.62, 0.955), (0.74, 0.975), (0.86, 1.0), (0.95, 0.96), (1.0, 0.90)],
        zbelt_k=[(0, 0.42), (0.05, 0.54), (0.14, 0.615), (0.24, 0.59), (0.36, 0.585), (0.50, 0.59),
                 (0.64, 0.60), (0.78, 0.61), (0.90, 0.60), (0.97, 0.58), (1.0, 0.54)],
        zfloor_k=[(0, 0.22), (0.08, 0.19), (0.3, 0.18), (0.7, 0.18), (0.9, 0.21), (1, 0.27)],
        c0=0.305, cp=0.445, cr0=0.76, c1=0.925, rear_fall=0.85,
        axf_f=0.20, axr_f=0.795, wr_f=0.405, wr_r=0.405, ww_f=0.32, ww_r=0.34, rim_r=0.27,
        spokes=5, twin=True, sill=0.215, arch_gap=0.07,
        wing='none', wing_h=0.0, splitter=False, canards=False, hood_vents=0, roof_scoop=False,
        louvers=0, side_intake=False, exhausts=4, diffuser_fins=4, fin=True,
    ),
}

def car(slug, base, arch, paint, accent, **ov):
    a = dict(ARCH[arch])
    a.update(ov)
    L, W, H = a['L'], a['W'], a['H']
    hf = H / a['H0']
    zf_scale = hf
    a['zfloor_k'] = [(s, v * zf_scale) for (s, v) in a['zfloor_k']]
    a['sill'] = a['sill'] * zf_scale
    a['axf'] = (a['axf_f'] - 0.5) * L
    a['axr'] = (a['axr_f'] - 0.5) * L
    a['paint'] = _hx(paint)
    a['accent'] = _hx(accent)
    a.setdefault('rim', _hx('#b9bdc6'))
    a.setdefault('caliper', a['accent'])
    a.setdefault('stripe', 'dual')
    # widen wheels a touch with scale of H
    a['wr_f'] = a['wr_f'] * (0.6 + 0.4 * hf)
    a['wr_r'] = a['wr_r'] * (0.6 + 0.4 * hf)
    a['rim_r'] = a['rim_r'] * (0.6 + 0.4 * hf)
    return {
        'slug': slug, 'base': base, 'arch': arch,
        'out': f"{OUT_DIR}/{slug}.glb",
        'spec': a,
    }

CARS = [
    # --- kestrel (GT3) ---
    car('kestrel-gt3', 'kestrel', 'gt3', '#e9e6dc', '#c81a22', stripe='side', rim=_hx('#d8b25a'), caliper=_hx('#d81f26')),
    car('kestrel-gt3s', 'kestrel', 'gt3', '#0c1d4f', '#18c8e8', stripe='dual', rim=_hx('#1b1e24'), caliper=_hx('#18c8e8')),
    # --- lemans ---
    car('lemans-laferrari', 'lemans', 'hyper', '#c41212', '#141414', L=4.70, W=2.12, H=1.16, stripe='none', wing='duck', wing_h=0.20),
    car('lemans-fxx', 'lemans', 'hyper', '#c81414', '#101010', L=4.72, W=2.16, H=1.14, stripe='side', wing='swan', wing_h=0.28, wing_aoa=11.0, canards=True, hood_vents=2),
    car('lemans-mc12', 'lemans', 'hyper', '#eef0f2', '#1a4fc4', L=5.14, W=2.16, H=1.16, stripe='side', wing='pedestal', wing_h=0.20, wing_chord=0.28),
    car('lemans-gt', 'lemans', 'hyper', '#1746a8', '#ff7a18', L=4.76, W=2.10, H=1.14, stripe='dual', wing='duck', wing_h=0.22),
    car('lemans-p1', 'lemans', 'hyper', '#f2b90c', '#151515', L=4.60, W=2.14, H=1.17, stripe='none', wing='duck', wing_h=0.24, roof_scoop=True),
    car('lemans-one', 'lemans', 'hyper', '#c9ccd2', '#1f6fd8', L=4.65, W=2.18, H=1.14, stripe='hood', wing='swan', wing_h=0.26, wing_aoa=10.0, roof_scoop=True),
    # --- hyper ---
    car('hyper-veneno', 'hyper', 'hyper', '#5a5f66', '#e0141c', L=5.02, W=2.20, H=1.15, stripe='side', wing='swan', wing_h=0.33, wing_span=0.96, wing_aoa=12.0, canards=True, hood_vents=2, roof_scoop=False),
    car('hyper-huayra', 'hyper', 'hyper', '#b8bcc2', '#202226', L=4.60, W=2.16, H=1.16, stripe='none', wing='duck', wing_h=0.22, side_intake=True),
    car('hyper-veyron', 'hyper', 'hyper', '#123064', '#0e0f12', L=4.52, W=2.12, H=1.19, stripe='side_side', wing='duck', wing_h=0.16, exhausts=4),
    car('hyper-tuatara', 'hyper', 'hyper', '#e8e9ea', '#20c8e0', L=4.50, W=2.10, H=1.12, stripe='dual', wing='duck', wing_h=0.22, rim=_hx('#26282e')),
    car('hyper-lykan', 'hyper', 'hyper', '#c9a24a', '#151515', L=4.80, W=2.12, H=1.18, stripe='none', wing='swan', wing_h=0.27, canards=True, hood_vents=2),
    # --- streets ---
    car('streets-gtr', 'streets', 'muscle', '#4a4e55', '#d01822', L=4.74, W=1.98, H=1.40, stripe='dual', wing='duck', exhausts=2),
    car('streets-ftype', 'streets', 'sport', '#1f4a34', '#c9a24a', L=4.48, W=1.94, H=1.30, stripe='none', wing='duck', spokes=7),
    car('streets-sls', 'streets', 'sport', '#b9bcc2', '#c01822', L=4.66, W=1.98, H=1.28, stripe='none', wing='duck', side_intake=False),
    car('streets-srt', 'streets', 'muscle', '#e2600c', '#121212', L=5.04, W=2.02, H=1.44, stripe='dual', hood_vents=2, wing='duck', wing_span=0.86),
    car('streets-furai', 'streets', 'sport', '#e86a10', '#18181a', L=4.56, W=2.00, H=1.06, c0=0.32, cp=0.465, cr0=0.53, c1=0.69, stripe='none', wing='swan', wing_h=0.26, wing_aoa=11.0, hood_vents=2, roof_scoop=True, spokes=5, twin=True),
    car('streets-urus', 'streets', 'suv', '#d9b40c', '#151515', stripe='none', rim=_hx('#22242a'), side_intake=False),
    car('streets-clio', 'streets', 'sport', '#2456b8', '#e8e8e8', L=4.06, W=1.86, H=1.42, c0=0.30, cp=0.44, cr0=0.62, c1=0.86, rear_fall=0.85, wr_f=0.33, wr_r=0.33, sill=0.15, stripe='side', wing='none', side_intake=False, hood_vents=0, spokes=5, twin=False),
]
