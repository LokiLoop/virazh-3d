#!/usr/bin/env python3
"""Build runtime PBR detail texture pack web/public/assets/tex/detail.bin.

Format (little endian): magic "VTEX", u32 version=1, u32 count=4,
u32 w=256, u32 h=256, then count layers of w*h*4 RGBA8 bytes.
Channels: R,G = tangent-space normal XY*0.5+0.5, B = roughness,
A = albedo luminance detail centred at 0.5.
Layers: 0 asphalt, 1 brick wall, 2 soil, 3 stone/concrete/rock.
"""
from pathlib import Path
import struct
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
TEX = ROOT / "assets/online/textures"
OUT = ROOT / "web/public/assets/tex/detail.bin"
W = H = 256
SIZE = 20 + 4 * W * H * 4
MAGIC = b"VTEX"


def load_rgb(path):
    return Image.open(path).convert("RGB").resize((W, H), Image.LANCZOS)


def load_gray(path):
    return Image.open(path).convert("L").resize((W, H), Image.LANCZOS)


def quantize(x):
    return np.floor(np.clip(x, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)


def encode_normals(nx, ny, nz):
    n = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-8
    return quantize(nx / n * 0.5 + 0.5), quantize(ny / n * 0.5 + 0.5)


def normal_from_image(img):
    a = np.asarray(img, dtype=np.float32) / 255.0 * 2.0 - 1.0
    return encode_normals(a[..., 0], a[..., 1], a[..., 2])


def normal_from_height(height, strength):
    # Wrapped finite differences -> seamless normals.
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * 0.5 * strength
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * 0.5 * strength
    ones = np.ones_like(height)
    return encode_normals(-dx, -dy, ones)


def albedo_alpha(lum, gain):
    mean = float(lum.mean())
    detail = 0.5 + (lum - mean) * gain
    return float(mean), quantize(np.clip(detail, 0.15, 0.85))


def pack_layer(r, g, b, a):
    layer = np.empty((H, W, 4), dtype=np.uint8)
    layer[..., 0] = r
    layer[..., 1] = g
    layer[..., 2] = b
    layer[..., 3] = a
    return layer


def value_noise(rng, cells):
    """Periodic (tileable) smooth value noise in roughly [-1, 1]."""
    grid = rng.random((cells, cells), dtype=np.float32)
    y = np.arange(H, dtype=np.float32) / H * cells
    x = np.arange(W, dtype=np.float32) / W * cells
    iy = np.floor(y).astype(int)
    ix = np.floor(x).astype(int)
    fy = (y - iy)
    fx = (x - ix)
    fy = fy * fy * (3 - 2 * fy)
    fx = fx * fx * (3 - 2 * fx)
    y0 = iy % cells
    y1 = (iy + 1) % cells
    x0 = ix % cells
    x1 = (ix + 1) % cells
    v00 = grid[np.ix_(y0, x0)]
    v10 = grid[np.ix_(y0, x1)]
    v01 = grid[np.ix_(y1, x0)]
    v11 = grid[np.ix_(y1, x1)]
    top = v00 + (v10 - v00) * fx[None, :]
    bot = v01 + (v11 - v01) * fx[None, :]
    return (top + (bot - top) * fy[:, None]) * 2.0 - 1.0


def fbm(rng, cells, octaves, persistence=0.5):
    out = np.zeros((H, W), dtype=np.float32)
    amp = 1.0
    total = 0.0
    for _ in range(octaves):
        out += amp * value_noise(rng, cells)
        total += amp
        amp *= persistence
        cells *= 2
    out /= total
    return out / (out.std() + 1e-8)


def wrapped_pebbles(rng, count, radius_range, amp_range):
    """Wrapped gaussian blobs, tileable on [0,1)^2."""
    u = (np.arange(W, dtype=np.float32) + 0.5) / W
    v = (np.arange(H, dtype=np.float32) + 0.5) / H
    out = np.zeros((H, W), dtype=np.float32)
    for _ in range(count):
        cx, cy = float(rng.random()), float(rng.random())
        dx = np.abs(u - cx)
        dx = np.minimum(dx, 1.0 - dx)
        dy = np.abs(v - cy)
        dy = np.minimum(dy, 1.0 - dy)
        rad = rng.uniform(*radius_range)
        amp = rng.uniform(*amp_range)
        # anisotropic pebble (random orientation/flattening)
        ang = rng.uniform(0, np.pi)
        ux = dx * np.cos(ang) + dy[:, None] * np.sin(ang)
        uy = -dx * np.sin(ang) + dy[:, None] * np.cos(ang)
        stretch = rng.uniform(0.6, 1.4)
        d2 = (ux / (rad * stretch)) ** 2 + (uy / (rad / stretch)) ** 2
        out += amp * np.exp(-0.5 * d2)
    return out


def make_asphalt():
    d = TEX / "polyhaven-asphalt-set-1k"
    name = "asphalt_02"
    diff = np.asarray(load_rgb(d / f"{name}_diff_1k.jpg"), dtype=np.float32) / 255.0
    lum = diff[..., 0] * 0.2126 + diff[..., 1] * 0.7152 + diff[..., 2] * 0.0722
    r, g = normal_from_image(load_rgb(d / f"{name}_nor_gl_1k.jpg"))
    rough_path = d / f"{name}_rough_1k.jpg"
    if rough_path.exists():
        rough = np.asarray(load_gray(rough_path), dtype=np.float32) / 255.0
    else:
        arm = np.asarray(load_rgb(d / f"{name}_arm_1k.jpg"), dtype=np.float32) / 255.0
        rough = arm[..., 1]
    mean, a = albedo_alpha(lum, 1.35)
    return pack_layer(r, g, quantize(rough), a), mean


def make_brick():
    d = TEX / "polyhaven-brick-wall-04-1k"
    name = "brick_wall_04"
    diff = np.asarray(load_rgb(d / f"{name}_diff_1k.jpg"), dtype=np.float32) / 255.0
    lum = diff[..., 0] * 0.2126 + diff[..., 1] * 0.7152 + diff[..., 2] * 0.0722
    r, g = normal_from_image(load_rgb(d / f"{name}_nor_gl_1k.jpg"))
    rough_path = d / f"{name}_rough_1k.jpg"
    if rough_path.exists():
        rough = np.asarray(load_gray(rough_path), dtype=np.float32) / 255.0
    else:
        arm = np.asarray(load_rgb(d / f"{name}_arm_1k.jpg"), dtype=np.float32) / 255.0
        rough = arm[..., 1]
    # Higher gain preserves mortar/brick contrast (still mostly inside 0.15..0.85).
    mean, a = albedo_alpha(lum, 1.35)
    return pack_layer(r, g, quantize(rough), a), mean


def make_soil():
    rng = np.random.default_rng(20261229)
    base = fbm(rng, 4, 5)
    fine = fbm(rng, 32, 3)
    pebbles = wrapped_pebbles(rng, 220, (0.006, 0.018), (0.5, 1.0))
    pits = wrapped_pebbles(rng, 50, (0.008, 0.02), (0.3, 0.7))
    height = base * 0.6 + fine * 0.25 + pebbles * 0.7 - pits * 0.5
    height /= height.std() + 1e-8
    r, g = normal_from_height(height, 7.0)
    rough = np.clip(0.86 + 0.05 * np.tanh(fine) - 0.18 * np.tanh(pebbles) + 0.08 * np.tanh(pits), 0.55, 0.98)
    lum = 0.32 + 0.10 * np.tanh(base) + 0.07 * np.tanh(fine) + 0.20 * np.tanh(pebbles) - 0.16 * np.tanh(pits)
    mean, a = albedo_alpha(lum, 1.0)
    return pack_layer(r, g, quantize(rough), a), mean


def make_stone():
    rng = np.random.default_rng(20261230)
    base = fbm(rng, 4, 5)
    mid = fbm(rng, 16, 4)
    fine = fbm(rng, 48, 3)
    crack_seed = value_noise(rng, 6) * 0.7 + value_noise(rng, 12) * 0.3
    crack = np.exp(-(crack_seed / 0.06) ** 2)  # thin wrapped crack ridges
    height = base * 0.55 + mid * 0.4 + fine * 0.18 - crack * 0.9
    height /= height.std() + 1e-8
    r, g = normal_from_height(height, 8.0)
    rough = np.clip(0.68 + 0.07 * np.tanh(base) + 0.06 * np.tanh(mid) + 0.16 * crack, 0.4, 0.95)
    lum = 0.46 + 0.10 * np.tanh(base) + 0.06 * np.tanh(mid) + 0.04 * np.tanh(fine) - 0.16 * crack
    mean, a = albedo_alpha(lum, 1.0)
    return pack_layer(r, g, quantize(rough), a), mean


def build():
    layers = []
    means = []
    for fn in (make_asphalt, make_brick, make_soil, make_stone):
        layer, mean = fn()
        layers.append(layer)
        means.append(mean)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    header = struct.pack("<4sIIII", MAGIC, 1, len(layers), W, H)
    with open(OUT, "wb") as f:
        f.write(header)
        for layer in layers:
            f.write(layer.tobytes(order="C"))
    return OUT, means


def verify():
    data = OUT.read_bytes()
    magic, version, count, w, h = struct.unpack_from("<4sIIII", data, 0)
    assert magic == MAGIC, f"bad magic {magic!r}"
    assert (version, count, w, h) == (1, 4, 256, 256), (version, count, w, h)
    assert len(data) == SIZE, f"size {len(data)} != {SIZE}"
    names = ("asphalt", "brick", "soil", "stone")
    print(f"OK {OUT}: {len(data)} bytes, magic={magic.decode()} version={version} count={count} {w}x{h}")
    offset = 20
    for i, name in enumerate(names):
        chunk = data[offset + i * W * H * 4: offset + (i + 1) * W * H * 4]
        arr = np.frombuffer(chunk, dtype=np.uint8).reshape(H, W, 4).astype(np.float32) / 255.0
        stats = []
        for c, label in enumerate("RGBA"):
            ch = arr[..., c]
            stats.append(f"{label} mean={ch.mean():.3f} std={ch.std():.3f} min={ch.min():.3f} max={ch.max():.3f}")
        print(f"layer {i} {name}: " + " | ".join(stats))
        assert abs(arr[..., 3].mean() - 0.5) < 0.03, f"{name} alpha mean {arr[..., 3].mean()}"
        assert 0.3 <= arr[..., 2].mean() <= 0.95, f"{name} rough mean {arr[..., 2].mean()}"


if __name__ == "__main__":
    out, means = build()
    print("albedo lum means:", [round(m, 3) for m in means])
    verify()
