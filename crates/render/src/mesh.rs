//! Procedural low-poly geometry. Everything is built on the CPU; the static
//! world becomes one vertex/index buffer, moving objects are merged each frame.

use glam::{Mat4, Vec3};
use virazh_sim::track::ROAD_HALF;
use virazh_sim::Track;

/// Vertex shared by every pipeline.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    /// uv.x == 1 marks "paintable" body panels; uv is otherwise free (road uses [x, s]).
    pub uv: [f32; 2],
    /// >= 0: lit with emissive blend. -1: road paint shader. -2: sea shader.
    pub kind: f32,
}

impl Vertex {
    pub const STRIDE: u64 = std::mem::size_of::<Vertex>() as u64;
}

pub const ROAD_KIND: f32 = -1.0;
pub const SEA_KIND: f32 = -2.0;
pub const BUILDING_KIND: f32 = -3.0;
pub const SHADOW_KIND: f32 = -4.0;
pub const BILLBOARD_KIND: f32 = -5.0;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    fn push_vert(&mut self, v: Vertex) -> u32 {
        let i = self.verts.len() as u32;
        self.verts.push(v);
        i
    }

    pub fn quad(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        normal: Vec3,
        color: [f32; 4],
        kind: f32,
        paint: bool,
    ) {
        let n = normal.normalize_or_zero().to_array();
        let uv = if paint { [1.0, 0.0] } else { [0.0, 0.0] };
        let base = self.verts.len() as u32;
        for p in [a, b, c, d] {
            self.verts.push(Vertex { pos: p.to_array(), normal: n, color, uv, kind });
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn tri(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        normal: Vec3,
        color: [f32; 4],
        kind: f32,
        paint: bool,
    ) {
        let n = normal.normalize_or_zero().to_array();
        let uv = if paint { [1.0, 0.0] } else { [0.0, 0.0] };
        let base = self.verts.len() as u32;
        for p in [a, b, c] {
            self.verts.push(Vertex { pos: p.to_array(), normal: n, color, uv, kind });
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Axis-aligned box in the current coordinate space.
    pub fn box_at(
        &mut self,
        center: Vec3,
        half: Vec3,
        color: [f32; 4],
        kind: f32,
        paint: bool,
    ) {
        let c = center;
        let h = half;
        let x0 = c.x - h.x;
        let x1 = c.x + h.x;
        let y0 = c.y - h.y;
        let y1 = c.y + h.y;
        let z0 = c.z - h.z;
        let z1 = c.z + h.z;
        // front +Z
        self.quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x0, y1, z1),
            Vec3::Z,
            color,
            kind,
            paint,
        );
        // back -Z
        self.quad(
            Vec3::new(x1, y0, z0),
            Vec3::new(x0, y0, z0),
            Vec3::new(x0, y1, z0),
            Vec3::new(x1, y1, z0),
            Vec3::NEG_Z,
            color,
            kind,
            paint,
        );
        // right +X
        self.quad(
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y1, z0),
            Vec3::new(x1, y1, z1),
            Vec3::X,
            color,
            kind,
            paint,
        );
        // left -X
        self.quad(
            Vec3::new(x0, y0, z0),
            Vec3::new(x0, y0, z1),
            Vec3::new(x0, y1, z1),
            Vec3::new(x0, y1, z0),
            Vec3::NEG_X,
            color,
            kind,
            paint,
        );
        // top +Y
        self.quad(
            Vec3::new(x0, y1, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x1, y1, z0),
            Vec3::new(x0, y1, z0),
            Vec3::Y,
            color,
            kind,
            paint,
        );
        // bottom -Y
        self.quad(
            Vec3::new(x0, y0, z0),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y0, z1),
            Vec3::new(x0, y0, z1),
            Vec3::NEG_Y,
            color,
            kind,
            paint,
        );
    }

    /// Append `src` with a rigid transform. `paint` recolors vertices flagged uv.x == 1.
    pub fn append(&mut self, src: &Mesh, model: &Mat4, paint: Option<[f32; 4]>) {
        let base = self.verts.len() as u32;
        for v in &src.verts {
            let p = model.transform_point3(Vec3::from_array(v.pos));
            let n = model.transform_vector3(Vec3::from_array(v.normal)).normalize_or_zero();
            let mut color = v.color;
            if v.uv[0] > 0.5 {
                if let Some(c) = paint {
                    color = [c[0], c[1], c[2], v.color[3]];
                }
            }
            self.verts.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                color,
                uv: v.uv,
                kind: v.kind,
            });
        }
        self.idx.extend(src.idx.iter().map(|i| i + base));
    }

    /// Quad with explicit per-vertex UVs (shader-driven surfaces).
    pub fn quad_uv(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        normal: Vec3,
        color: [f32; 4],
        kind: f32,
        uvs: [[f32; 2]; 4],
    ) {
        let n = normal.normalize_or_zero().to_array();
        let base = self.verts.len() as u32;
        for (p, uv) in [a, b, c, d].into_iter().zip(uvs) {
            self.verts.push(Vertex { pos: p.to_array(), normal: n, color, uv, kind });
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Soft elliptical ground shadow under a car (local XZ plane, y slightly above the road).
    pub fn blob_shadow(&mut self, model: &Mat4) {
        let hw = 1.24f32;
        let hl = 2.58f32;
        let y = 0.05f32;
        let pts = [
            Vec3::new(-hw, y, hl),
            Vec3::new(hw, y, hl),
            Vec3::new(hw, y, -hl),
            Vec3::new(-hw, y, -hl),
        ];
        let uvs = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let base = self.verts.len() as u32;
        for (p, uv) in pts.iter().zip(uvs) {
            let wp = model.transform_point3(*p);
            self.verts.push(Vertex {
                pos: wp.to_array(),
                normal: [0.0, 1.0, 0.0],
                color: [0.0, 0.0, 0.0, 0.62],
                uv,
                kind: SHADOW_KIND,
            });
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn append_raw(&mut self, other: &Mesh) {
        let base = self.verts.len() as u32;
        self.verts.extend_from_slice(&other.verts);
        self.idx.extend(other.idx.iter().map(|i| i + base));
    }
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> [f32; 4] {
    [r, g, b, a]
}

/// Low-poly cylinder along the local X axis (wheels).
fn cyl_x(mesh: &mut Mesh, center: Vec3, radius: f32, half_w: f32, color: [f32; 4], sides: usize) {
    let x0 = center.x - half_w;
    let x1 = center.x + half_w;
    for i in 0..sides {
        let a0 = i as f32 / sides as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let p0 = Vec3::new(0.0, center.y + c0 * radius, center.z + s0 * radius);
        let p1 = Vec3::new(0.0, center.y + c1 * radius, center.z + s1 * radius);
        let n = Vec3::new(0.0, (c0 + c1) * 0.5, (s0 + s1) * 0.5);
        // tread
        mesh.quad(
            Vec3::new(x0, p0.y, p0.z),
            Vec3::new(x1, p0.y, p0.z),
            Vec3::new(x1, p1.y, p1.z),
            Vec3::new(x0, p1.y, p1.z),
            n,
            color,
            0.0,
            false,
        );
        // hub caps (both sides)
        let hub = [color[0] * 1.6 + 0.06, color[1] * 1.6 + 0.06, color[2] * 1.6 + 0.06, 1.0];
        for (x, nx) in [(x1, Vec3::X), (x0, Vec3::NEG_X)] {
            mesh.tri(
                Vec3::new(x, center.y, center.z),
                Vec3::new(x, p0.y, p0.z),
                Vec3::new(x, p1.y, p1.z),
                nx,
                hub,
                0.0,
                false,
            );
        }
    }
}

fn cyl_z(mesh: &mut Mesh, half_w: f32, radius: f32, color: [f32; 4], kind: f32, sides: usize) {
    let z0 = -half_w;
    let z1 = half_w;
    for i in 0..sides {
        let a0 = i as f32 / sides as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let p0 = Vec3::new(c0 * radius, s0 * radius, 0.0);
        let p1 = Vec3::new(c1 * radius, s1 * radius, 0.0);
        let n = Vec3::new((c0 + c1) * 0.5, (s0 + s1) * 0.5, 0.0);
        mesh.quad(
            Vec3::new(p0.x, p0.y, z1),
            Vec3::new(p1.x, p1.y, z1),
            Vec3::new(p1.x, p1.y, z0),
            Vec3::new(p0.x, p0.y, z0),
            n,
            color,
            kind,
            false,
        );
        for (z, nz) in [(z1, Vec3::Z), (z0, Vec3::NEG_Z)] {
            mesh.tri(
                Vec3::new(0.0, 0.0, z),
                Vec3::new(p0.x, p0.y, z),
                Vec3::new(p1.x, p1.y, z),
                nz,
                color,
                kind,
                false,
            );
        }
    }
}

/// Player/rival car template. Local space: +X right, +Y up, +Z forward, origin on the road.
pub fn car_template() -> Mesh {
    let mut m = Mesh::new();
    let glass = rgba(0.07, 0.09, 0.16, 1.0);
    let dark = rgba(0.05, 0.05, 0.07, 1.0);
    let tyre = rgba(0.035, 0.035, 0.045, 1.0);
    let white = rgba(1.0, 1.0, 1.0, 1.0); // painted by caller
    let head = rgba(1.0, 0.9, 0.62, 1.0);
    let tail = rgba(1.0, 0.16, 0.12, 1.0);

    // main chassis
    m.box_at(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.92, 0.27, 2.05), white, 0.0, true);
    // lower skirt (dark)
    m.box_at(Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.96, 0.1, 2.0), dark, 0.0, false);
    // nose wedge
    m.box_at(Vec3::new(0.0, 0.62, 1.78), Vec3::new(0.86, 0.16, 0.42), white, 0.0, true);
    // hood slope hint
    m.box_at(Vec3::new(0.0, 0.72, 1.15), Vec3::new(0.84, 0.08, 0.6), white, 0.0, true);
    // cabin (glass) + roof
    m.box_at(Vec3::new(0.0, 1.0, -0.28), Vec3::new(0.72, 0.24, 1.02), glass, 0.0, false);
    m.box_at(Vec3::new(0.0, 1.25, -0.36), Vec3::new(0.68, 0.04, 0.8), white, 0.0, true);
    // side pillars in body colour
    for sx in [-1.0f32, 1.0] {
        m.box_at(Vec3::new(sx * 0.73, 1.02, -0.3), Vec3::new(0.035, 0.24, 1.02), white, 0.0, true);
    }
    // rear deck
    m.box_at(Vec3::new(0.0, 0.86, -1.55), Vec3::new(0.88, 0.13, 0.5), white, 0.0, true);
    // spoiler
    for sx in [-1.0f32, 1.0] {
        m.box_at(Vec3::new(sx * 0.62, 1.06, -1.86), Vec3::new(0.05, 0.16, 0.08), dark, 0.0, false);
    }
    m.box_at(Vec3::new(0.0, 1.23, -1.9), Vec3::new(0.92, 0.045, 0.24), white, 0.0, true);
    // wheels
    for (sx, sz) in [(-1.0f32, 1.32f32), (1.0, 1.32), (-1.0, -1.3), (1.0, -1.3)] {
        cyl_x(&mut m, Vec3::new(sx * 0.86, 0.37, sz), 0.37, 0.16, tyre, 10);
    }
    // headlights
    for sx in [-1.0f32, 1.0] {
        m.box_at(Vec3::new(sx * 0.6, 0.63, 2.17), Vec3::new(0.2, 0.055, 0.04), head, 1.0, false);
    }
    // taillights
    for sx in [-1.0f32, 1.0] {
        m.box_at(Vec3::new(sx * 0.6, 0.72, -2.08), Vec3::new(0.24, 0.05, 0.04), tail, 1.0, false);
    }
    // underglow strip
    let glow = rgba(0.05, 0.85, 1.0, 1.0);
    m.box_at(Vec3::new(0.0, 0.13, 0.0), Vec3::new(0.8, 0.025, 1.85), glow, 0.85, false);
    m
}

/// Spinning coin: octagon disc in the XY plane, thickness along Z.
pub fn coin_template() -> Mesh {
    let mut m = Mesh::new();
    let gold = rgba(1.0, 0.80, 0.22, 1.0);
    let rim = rgba(1.0, 0.62, 0.10, 1.0);
    cyl_z(&mut m, 0.07, 0.55, gold, 0.75, 8);
    // inner face highlight
    cyl_z(&mut m, 0.075, 0.34, rim, 0.95, 8);
    m
}

/// Cheap deterministic hash noise for prop jitter.
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(2654435761);
    x ^= x >> 15;
    x = x.wrapping_mul(2246822519);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65535.0
}

fn palm(mesh: &mut Mesh, base: Vec3, height: f32, seed: u32) {
    let ang = hash(seed) * std::f32::consts::TAU;
    let bend_dir = Vec3::new(ang.cos(), 0.0, ang.sin());
    let bend = 0.45 + hash(seed + 5) * 1.1;
    let trunk = rgba(0.26, 0.16, 0.12, 1.0);
    let trunk_hi = rgba(0.42, 0.27, 0.18, 1.0);
    let leaf_dark = rgba(0.04, 0.19, 0.16, 1.0);
    let leaf = rgba(0.07, 0.31, 0.21, 1.0);
    let leaf_hi = rgba(0.17, 0.45, 0.25, 1.0);
    let segs = 5;
    let sides = 5;
    let mut prev_center = base;
    let mut prev_r = 0.26;
    for seg in 0..segs {
        let t1 = (seg + 1) as f32 / segs as f32;
        let c1 = base + Vec3::Y * (height * t1) + bend_dir * (bend * t1 * t1) * 0.5;
        let r1 = 0.26 - 0.12 * t1;
        let col = if seg % 2 == 0 { trunk } else { trunk_hi };
        for i in 0..sides {
            let a0 = i as f32 / sides as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1n) = a1.sin_cos();
            let p0 = prev_center + Vec3::new(c0 * prev_r, 0.0, s0 * prev_r);
            let p1 = prev_center + Vec3::new(c1n * prev_r, 0.0, s1 * prev_r);
            let q0 = c1 + Vec3::new(c0 * r1, 0.0, s0 * r1);
            let q1 = c1 + Vec3::new(c1n * r1, 0.0, s1 * r1);
            let n = Vec3::new((c0 + c1n) * 0.5, 0.15, (s0 + s1) * 0.5);
            mesh.quad(p0, p1, q1, q0, n, col, 0.0, false);
        }
        prev_center = c1;
        prev_r = r1;
    }
    let top = prev_center + Vec3::Y * 0.14;
    let fronds = 11;
    for i in 0..fronds {
        let a = i as f32 / fronds as f32 * std::f32::consts::TAU + hash(seed + i as u32) * 0.4;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = 2.0 + hash(seed * 3 + i as u32) * 0.95;
        let droop = 0.95 + hash(seed + 7 + i as u32) * 0.6;
        let mid = top + dir * (len * 0.46) + Vec3::Y * 0.42;
        let tip = top + dir * len - Vec3::Y * droop;
        let w0 = side * (0.30 * (0.82 + hash(seed + 13 + i as u32) * 0.34));
        let w1 = side * (0.16 * (0.82 + hash(seed + 13 + i as u32) * 0.34));
        let col = if i % 3 == 0 { leaf_hi } else if i % 3 == 1 { leaf } else { leaf_dark };
        let n = Vec3::new(dir.x * 0.32, 0.9, dir.z * 0.32);
        mesh.tri(top, mid + w0, mid, n, col, 0.0, false);
        mesh.tri(top, mid, mid - w0, n, col, 0.0, false);
        mesh.tri(mid, mid + w0, tip, n, col, 0.0, false);
        mesh.tri(mid, tip, mid - w0, n, col, 0.0, false);
        mesh.tri(tip, mid + w1, tip + dir * 0.5 - Vec3::Y * 0.25, n, col, 0.0, false);
        mesh.tri(tip, tip + dir * 0.5 - Vec3::Y * 0.25, mid - w1, n, col, 0.0, false);
    }
}

fn lamp(mesh: &mut Mesh, base: Vec3, toward_road: Vec3) {
    let metal = rgba(0.09, 0.09, 0.15, 1.0);
    mesh.box_at(base + Vec3::Y * 3.2, Vec3::new(0.075, 3.2, 0.075), metal, 0.0, false);
    // curved arm approximated with two segments reaching over the road
    let arm1 = base + Vec3::Y * 6.5 + toward_road * 0.35;
    let arm2 = base + Vec3::Y * 6.85 + toward_road * 1.05;
    let along_x = toward_road.x.abs() >= toward_road.z.abs();
    let arm_half = |len: f32| {
        if along_x {
            Vec3::new(len, 0.055, 0.055)
        } else {
            Vec3::new(0.055, 0.055, len)
        }
    };
    mesh.box_at(arm1, arm_half(0.42), metal, 0.0, false);
    mesh.box_at(arm2, arm_half(0.42), metal, 0.0, false);
    let head = base + Vec3::Y * 6.8 + toward_road * 1.45;
    mesh.box_at(head + Vec3::Y * 0.06, Vec3::new(0.26, 0.05, 0.15), metal, 0.0, false);
    let glow = base + Vec3::Y * 6.74 + toward_road * 1.45;
    mesh.box_at(glow, Vec3::new(0.21, 0.05, 0.11), rgba(1.0, 0.82, 0.52, 1.0), 1.0, false);
}

fn mountain(mesh: &mut Mesh, base: Vec3, radius: f32, height: f32, seed: u32) {
    let col = if seed % 2 == 0 { rgba(0.24, 0.12, 0.38, 1.0) } else { rgba(0.19, 0.10, 0.34, 1.0) };
    let col_hi = rgba(0.38, 0.18, 0.44, 1.0);
    let col_low = rgba(0.13, 0.08, 0.27, 1.0);
    let peak = base + Vec3::new((hash(seed) - 0.5) * radius * 0.5, height, (hash(seed + 1) - 0.5) * radius * 0.5);
    let sides = 6;
    for i in 0..sides {
        let a0 = i as f32 / sides as f32 * std::f32::consts::TAU + seed as f32 * 0.4;
        let a1 = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU + seed as f32 * 0.4;
        let r0 = radius * (0.75 + hash(seed + i as u32) * 0.5);
        let r1 = radius * (0.75 + hash(seed + i as u32 + 11) * 0.5);
        let p0 = base + Vec3::new(a0.cos() * r0, 0.0, a0.sin() * r0);
        let p1 = base + Vec3::new(a1.cos() * r1, 0.0, a1.sin() * r1);
        let m0 = base + Vec3::new(a0.cos() * r0 * 0.55, height * 0.5, a0.sin() * r0 * 0.55);
        let m1 = base + Vec3::new(a1.cos() * r1 * 0.55, height * 0.5, a1.sin() * r1 * 0.55);
        let n = Vec3::new((a0 + a1).cos() * 0.4, 0.85, (a0 + a1).sin() * 0.4);
        let c = if i % 2 == 0 { col } else { col_hi };
        mesh.quad(p0, p1, m1, m0, n, col_low, 0.0, false);
        mesh.tri(m0, m1, peak, n, c, 0.0, false);
    }
}

/// Rock cliff rising from the sea (kind 0, shaded).
fn cliff(mesh: &mut Mesh, base: Vec3, radius: f32, height: f32, seed: u32) {
    let low = rgba(0.11, 0.085, 0.18, 1.0);
    let top = rgba(0.27, 0.19, 0.31, 1.0);
    let sides = 7;
    let peak = base + Vec3::new((hash(seed) - 0.5) * radius * 0.6, height, (hash(seed + 3) - 0.5) * radius * 0.6);
    let mut ring0 = Vec::new();
    let mut ring1 = Vec::new();
    for i in 0..sides {
        let a = i as f32 / sides as f32 * TAU_2 + seed as f32 * 0.7;
        let r0 = radius * (0.8 + hash(seed + i as u32) * 0.45);
        let r1 = radius * (0.5 + hash(seed + i as u32 + 9) * 0.35);
        let p0 = base + Vec3::new(a.cos() * r0, -1.0, a.sin() * r0);
        let p1 = base + Vec3::new(a.cos() * r1, height * 0.55, a.sin() * r1);
        ring0.push(p0);
        ring1.push(p1);
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        let n = Vec3::new((ring0[i].x + ring0[j].x) * 0.5 - base.x, 0.6 * radius, (ring0[i].z + ring0[j].z) * 0.5 - base.z);
        mesh.quad(ring0[i], ring0[j], ring1[j], ring1[i], n, low, 0.0, false);
        let nm = Vec3::new((ring1[i].x + ring1[j].x) * 0.5 - base.x, radius, (ring1[i].z + ring1[j].z) * 0.5 - base.z);
        mesh.tri(ring1[i], ring1[j], peak, nm, top, 0.0, false);
    }
}

const TAU_2: f32 = std::f32::consts::TAU;

fn hright(f: &virazh_sim::Frame) -> Vec3 {
    Vec3::new(f.right.x, 0.0, f.right.z).normalize_or_zero()
}

fn hfwd(f: &virazh_sim::Frame) -> Vec3 {
    Vec3::new(f.tangent.x, 0.0, f.tangent.z).normalize_or_zero()
}

/// Neon-lit tower with a procedural window facade. `d` = lateral track offset, `base_y` = ground height.
fn building(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, w: f32, dep: f32, h: f32, col: [f32; 4], seed: u32) {
    let r = hright(f);
    let fw = hfwd(f);
    let ground = Vec3::new(f.pos.x, 0.0, f.pos.z) + r * d + Vec3::Y * base_y;
    let c = ground + Vec3::Y * (h * 0.5);
    let hw = w * 0.5;
    let hd = dep * 0.5;
    let p = |lx: f32, ly: f32, lz: f32| c + r * lx + Vec3::Y * ly + fw * lz;
    // walls: uv = metres along wall, metres above ground
    m.quad_uv(
        p(-hw, -h * 0.5, hd), p(hw, -h * 0.5, hd), p(hw, h * 0.5, hd), p(-hw, h * 0.5, hd),
        fw, col, BUILDING_KIND,
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
    );
    m.quad_uv(
        p(hw, -h * 0.5, -hd), p(-hw, -h * 0.5, -hd), p(-hw, h * 0.5, -hd), p(hw, h * 0.5, -hd),
        -fw, col, BUILDING_KIND,
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
    );
    m.quad_uv(
        p(hw, -h * 0.5, hd), p(hw, -h * 0.5, -hd), p(hw, h * 0.5, -hd), p(hw, h * 0.5, hd),
        r, col, BUILDING_KIND,
        [[0.0, 0.0], [dep, 0.0], [dep, h], [0.0, h]],
    );
    m.quad_uv(
        p(-hw, -h * 0.5, -hd), p(-hw, -h * 0.5, hd), p(-hw, h * 0.5, hd), p(-hw, h * 0.5, -hd),
        -r, col, BUILDING_KIND,
        [[0.0, 0.0], [dep, 0.0], [dep, h], [0.0, h]],
    );
    // roof slab + parapet
    let roof = [col[0] * 0.32, col[1] * 0.32, col[2] * 0.4, 1.0];
    let top = base_y + h;
    m.quad(
        p(-hw, h * 0.5, hd), p(hw, h * 0.5, hd), p(hw, h * 0.5, -hd), p(-hw, h * 0.5, -hd),
        Vec3::Y, roof, 0.0, false,
    );
    // neon accent line along the road-facing top edge
    let accents = [
        [0.25, 0.92, 1.0, 1.0],
        [1.0, 0.26, 0.68, 1.0],
        [1.0, 0.72, 0.30, 1.0],
    ];
    let acc = accents[(seed as usize) % accents.len()];
    let sgn = if d > 0.0 { -1.0f32 } else { 1.0f32 };
    let fx = sgn * (hw + 0.06);
    let y0 = h * 0.5 - 1.15;
    let y1 = h * 0.5 - 0.8;
    m.quad_uv(
        p(fx, y0, -hd + 0.4), p(fx, y0, hd - 0.4), p(fx, y1, hd - 0.4), p(fx, y1, -hd + 0.4),
        sgn * r, acc, 1.0, [[0.0, 0.0], [dep, 0.0], [dep, 1.0], [0.0, 1.0]],
    );
    // vertical neon corner strip
    let cz = hd - 0.25;
    let cx = fx + sgn * 0.02;
    m.quad_uv(
        p(cx - 0.14 * sgn, -h * 0.5 + 1.0, cz), p(cx + 0.14 * sgn, -h * 0.5 + 1.0, cz),
        p(cx + 0.14 * sgn, y1, cz), p(cx - 0.14 * sgn, y1, cz),
        sgn * r, acc, 0.85,
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    );
    // antenna + beacon on tall towers
    if h > 34.0 {
        let ax = c.x - r.x * (hw * 0.3) - fw.x * (hd * 0.3);
        let az = c.z - r.z * (hw * 0.3) - fw.z * (hd * 0.3);
        let base_p = Vec3::new(ax, top, az);
        m.box_at(base_p + Vec3::Y * 2.4, Vec3::new(0.08, 2.4, 0.08), rgba(0.12, 0.11, 0.2, 1.0), 0.0, false);
        m.box_at(base_p + Vec3::Y * 4.95, Vec3::new(0.17, 0.17, 0.17), rgba(1.0, 0.16, 0.2, 1.0), 1.0, false);
    }
}

/// Roadside neon billboard facing the road.
fn billboard(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, w: f32, hh: f32, y_bottom: f32) {
    let r = hright(f);
    let fw = hfwd(f);
    let base = Vec3::new(f.pos.x, 0.0, f.pos.z) + r * d + Vec3::Y * base_y;
    let to_road = -d.signum() * r;
    let post = rgba(0.10, 0.085, 0.17, 1.0);
    let mid_y = y_bottom + hh * 0.5;
    for sx in [-w * 0.32, w * 0.32] {
        let pp = base + fw * sx;
        let ph = mid_y * 0.5 + 1.0;
        // slim posts aligned along the track width
        m.box_at(pp + Vec3::Y * ph, Vec3::new(0.09, ph, 0.09), post, 0.0, false);
    }
    let c = base + Vec3::Y * mid_y - to_road * 0.08;
    let hw = w * 0.5;
    let hh2 = hh * 0.5;
    let a = c - fw * hw - Vec3::Y * hh2;
    let b = c + fw * hw - Vec3::Y * hh2;
    let cc = c + fw * hw + Vec3::Y * hh2;
    let dd = c - fw * hw + Vec3::Y * hh2;
    m.quad_uv(a, b, cc, dd, to_road, [1.0, 1.0, 1.0, 1.0], BILLBOARD_KIND, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    // dark casing on the back
    let cb = c + to_road * 0.16;
    let dark = rgba(0.09, 0.075, 0.15, 1.0);
    m.quad(
        cb + fw * hw - Vec3::Y * hh2, cb - fw * hw - Vec3::Y * hh2,
        cb - fw * hw + Vec3::Y * hh2, cb + fw * hw + Vec3::Y * hh2,
        -to_road, dark, 0.0, false,
    );
    // frame border sides (top/bottom/left/right) so the panel has thickness
    let th = Vec3::Y * 0.12;
    m.quad(a, b, b + th, a + th, to_road, dark, 0.0, false);
    m.quad(dd + th, cc + th, cc, dd, to_road, dark, 0.0, false);
}

fn arch(mesh: &mut Mesh, frame: &virazh_sim::Frame) {
    let model = Mat4::from_cols(
        frame.right.extend(0.0),
        frame.up.extend(0.0),
        frame.tangent.extend(0.0),
        frame.pos.extend(1.0),
    );
    let mut local = Mesh::new();
    let steel = rgba(0.09, 0.085, 0.15, 1.0);
    let glow_a = rgba(1.0, 0.20, 0.62, 1.0);
    let glow_b = rgba(0.25, 0.90, 1.0, 1.0);
    let glow_c = rgba(1.0, 0.80, 0.32, 1.0);
    let h = ROAD_HALF + 1.5;
    for side in [-1.0f32, 1.0] {
        local.box_at(Vec3::new(side * h, 3.8, 0.0), Vec3::new(0.38, 3.8, 0.5), steel, 0.0, false);
        local.box_at(Vec3::new(side * h, 4.8, 0.52), Vec3::new(0.2, 2.2, 0.04), glow_b, 0.9, false);
        local.box_at(Vec3::new(side * h, 4.8, -0.52), Vec3::new(0.2, 2.2, 0.04), glow_b, 0.9, false);
        local.box_at(Vec3::new(side * h - side * 0.4, 4.8, 0.0), Vec3::new(0.05, 2.4, 0.36), glow_a, 0.9, false);
    }
    // top beam
    local.box_at(Vec3::new(0.0, 7.75, 0.0), Vec3::new(h + 0.38, 0.42, 0.55), steel, 0.0, false);
    let cells = 11;
    let span = (h - 0.3) * 2.0;
    for i in 0..cells {
        let x = -h + 0.3 + span * (i as f32 + 0.5) / cells as f32;
        let col = match i % 3 {
            0 => glow_b,
            1 => glow_c,
            _ => glow_a,
        };
        local.box_at(Vec3::new(x, 7.75, 0.58), Vec3::new(span / cells as f32 * 0.38, 0.22, 0.03), col, 1.0, false);
        local.box_at(Vec3::new(x, 7.75, -0.58), Vec3::new(span / cells as f32 * 0.38, 0.22, 0.03), col, 1.0, false);
    }
    mesh.append(&local, &model, None);
}

/// Builds the whole static sunset-coast world for a track.
pub fn build_world(track: &Track) -> Mesh {
    let mut m = Mesh::new();
    let half = track.half_width;
    let s_end = track.length + 60.0;
    let road_col = rgba(0.09, 0.085, 0.12, 1.0);

    // ---- sea plane (kind -2)
    {
        let y = -6.0;
        let a = Vec3::new(-700.0, y, -250.0);
        let b = Vec3::new(700.0, y, -250.0);
        let c = Vec3::new(700.0, y, s_end + 350.0);
        let d = Vec3::new(-700.0, y, s_end + 350.0);
        for v in [a, b, c, d] {
            m.verts.push(Vertex {
                pos: v.to_array(),
                normal: [0.0, 1.0, 0.0],
                color: rgba(0.05, 0.14, 0.27, 1.0),
                uv: [v.x / 18.0, v.z / 18.0],
                kind: SEA_KIND,
            });
        }
        let base = m.verts.len() as u32 - 4;
        m.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    // ---- road ribbon (kind -1) with shader-painted markings
    {
        let step = 2.0;
        let cols = 6usize;
        let n_rows = ((s_end + 60.0) / step).ceil() as usize + 1;
        let base = m.verts.len() as u32;
        for row in 0..n_rows {
            let s = -60.0 + row as f32 * step;
            let f = track.frame(s);
            let ramp = track.ramp_height(s);
            for col in 0..=cols {
                let t = col as f32 / cols as f32 * 2.0 - 1.0;
                let d = t * half;
                let p = f.pos + f.right * d + Vec3::Y * ramp + f.up * 0.02;
                m.verts.push(Vertex {
                    pos: p.to_array(),
                    normal: f.up.to_array(),
                    color: road_col,
                    uv: [d / half, s],
                    kind: ROAD_KIND,
                });
            }
        }
        let row_w = (cols + 1) as u32;
        for row in 0..(n_rows as u32 - 1) {
            for col in 0..(cols as u32) {
                let a = base + row * row_w + col;
                let b = a + 1;
                let c = a + row_w + 1;
                let d = a + row_w;
                m.idx.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
    }

    // ---- embankments: natural coast on the right, city promenade + shelf on the left
    {
        let step = 4.0;
        let n_rows = ((s_end + 40.0) / step).ceil() as usize + 1;
        let sand = rgba(0.50, 0.31, 0.26, 1.0);
        let sand_mid = rgba(0.40, 0.24, 0.24, 1.0);
        let wet = rgba(0.22, 0.13, 0.22, 1.0);
        let rock_dark = rgba(0.13, 0.09, 0.20, 1.0);
        let deep = rgba(0.07, 0.055, 0.14, 1.0);
        let concrete = rgba(0.44, 0.35, 0.46, 1.0);
        let promenade = rgba(0.30, 0.235, 0.39, 1.0);
        let city_edge = rgba(0.25, 0.18, 0.33, 1.0);
        let city_ground = rgba(0.16, 0.125, 0.26, 1.0);
        let profiles: [(f32, Vec<(f32, f32, [f32; 4])>); 2] = [
            (
                1.0,
                vec![
                    (half, 0.0, sand),
                    (half + 3.0, -0.25, sand),
                    (half + 8.0, -1.35, sand_mid),
                    (half + 10.5, -2.6, wet),
                    (half + 12.5, -6.0, rock_dark),
                ],
            ),
            (
                -1.0,
                vec![
                    (half, 0.0, sand),
                    (half + 1.8, -0.05, sand_mid),
                    (half + 2.6, 0.20, concrete),
                    (half + 10.2, 0.20, promenade),
                    (half + 11.4, 0.32, city_edge),
                    (half + 58.0, 0.32, city_ground),
                    (half + 61.0, -6.0, deep),
                ],
            ),
        ];
        for (side, prof) in &profiles {
            let base = m.verts.len() as u32;
            let rw = prof.len() as u32;
            for row in 0..n_rows {
                let s = -40.0 + row as f32 * step;
                let f = track.frame(s);
                for (off, drop, c) in prof {
                    let p = f.pos + f.right * (side * off) + Vec3::Y * drop;
                    m.verts.push(Vertex {
                        pos: p.to_array(),
                        normal: [0.0, 1.0, 0.0],
                        color: *c,
                        uv: [0.0, 0.0],
                        kind: 0.0,
                    });
                }
            }
            for row in 0..(n_rows as u32 - 1) {
                for col in 0..(rw - 1) {
                    let a = base + row * rw + col;
                    let b = a + 1;
                    let c = a + rw + 1;
                    let d = a + rw;
                    m.idx.extend_from_slice(&[a, b, c, a, c, d]);
                }
            }
        }
    }

    // ---- steel guardrails with posts and reflectors
    {
        let rail_col = rgba(0.74, 0.72, 0.80, 1.0);
        let post_col = rgba(0.20, 0.18, 0.28, 1.0);
        let refl = rgba(1.0, 0.52, 0.16, 1.0);
        let step = 4.0f32;
        let n = (s_end / step) as usize;
        for side in [-1.0f32, 1.0] {
            for i in 0..n {
                let s0 = i as f32 * step;
                let s1 = s0 + step;
                let f0 = track.frame(s0);
                let f1 = track.frame(s1);
                let d = side * (half + 0.35);
                let b0 = f0.pos + f0.right * d;
                let b1 = f1.pos + f1.right * d;
                let inward = -f0.right * side;
                let (y0, y1) = (0.42f32, 0.72f32);
                let t0 = b0 + Vec3::Y * y0;
                let t1 = b1 + Vec3::Y * y0;
                let u0 = b0 + Vec3::Y * y1;
                let u1 = b1 + Vec3::Y * y1;
                let th = inward * 0.16;
                // road-facing face, top lip, back face
                m.quad(t0, t1, u1, u0, inward, rail_col, 0.3, false);
                m.quad(u0, u1, u1 - th, u0 - th, Vec3::Y, rail_col, 0.35, false);
                m.quad(u1 - th, u0 - th, t0 - th, t1 - th, -inward, rail_col, 0.15, false);
                // post
                let pc = b0 + Vec3::Y * 0.36 - inward * 0.08;
                m.box_at(pc, Vec3::new(0.07, 0.36, 0.07), post_col, 0.0, false);
                // reflector
                if i % 2 == 0 {
                    let rc = b0 + Vec3::Y * 0.57 + inward * 0.02;
                    m.box_at(rc, Vec3::new(0.11, 0.045, 0.02), refl, 1.0, false);
                }
            }
        }
    }

    // ---- rock cliffs / islets off the natural coast
    {
        let mut i = 0u32;
        let mut s = 14.0f32;
        while s < track.length + 30.0 {
            let hsh = hash(i * 7 + 2);
            if hsh > 0.28 {
                let f = track.frame(s);
                let d = half + 20.0 + hash(i * 11 + 5) * 26.0;
                let r = 3.2 + hash(i * 13 + 1) * 4.6;
                let h = 4.0 + hash(i * 5 + 8) * 10.0;
                let p = f.pos + f.right * d;
                let base = Vec3::new(p.x, -6.0, p.z);
                cliff(&mut m, base, r, h, i * 19 + 5);
                if hash(i * 17 + 3) > 0.45 {
                    let d2 = d + r * 1.5 + 2.0;
                    let p2 = f.pos + f.right * d2 - f.tangent * 3.0;
                    let base2 = Vec3::new(p2.x, -6.0, p2.z);
                    cliff(&mut m, base2, r * 0.65, h * 0.6, i * 23 + 9);
                }
                if h > 9.0 && hash(i * 29 + 4) > 0.3 {
                    let pc = Vec3::new(base.x, -6.0 + h * 0.78, base.z);
                    palm(&mut m, pc, 4.4 + hash(i * 3 + 7) * 1.8, i * 31 + 2);
                }
            }
            s += 52.0 + hash(i * 3 + 1) * 26.0;
            i += 1;
        }
    }

    // ---- palms: coastline + city promenade
    {
        let step = 27.0;
        let count = (s_end / step) as u32;
        for i in 0..count {
            let s = 8.0 + i as f32 * step + (hash(i * 7 + 1) - 0.5) * 8.0;
            let f = track.frame(s);
            let d = half + 5.4 + hash(i * 13 + 5) * 3.4;
            let base = f.pos + f.right * d + Vec3::Y * (-0.5);
            let h = 5.8 + hash(i * 3 + 2) * 2.8;
            palm(&mut m, base, h, i * 17 + 3);
            if hash(i * 37 + 9) > 0.62 {
                let base2 = base + f.tangent * 1.6 + f.right * 0.9 + Vec3::Y * (-0.1);
                palm(&mut m, base2, 3.8 + hash(i * 5 + 2) * 1.6, i * 41 + 7);
            }
        }
        let step = 37.0;
        let count = (s_end / step) as u32;
        for i in 0..count {
            let s = 22.0 + i as f32 * step + (hash(i * 19 + 3) - 0.5) * 10.0;
            let f = track.frame(s);
            let d = -(half + 5.8 + hash(i * 11 + 7) * 2.8);
            let base = f.pos + f.right * d + Vec3::Y * 0.2;
            let h = 4.6 + hash(i * 5 + 4) * 2.3;
            palm(&mut m, base, h, i * 23 + 11);
        }
    }

    // ---- street lamps
    {
        let step = 44.0f32;
        let count = (s_end / step) as u32;
        for i in 0..count {
            let s = 24.0 + i as f32 * step;
            let f = track.frame(s);
            // city side lamp
            let d = -(half + 2.25);
            let base = f.pos + f.right * d + Vec3::Y * 0.2;
            lamp(&mut m, base, f.right);
            // natural side lamp every other bay
            if i % 2 == 1 {
                let s2 = s + step * 0.5;
                let f2 = track.frame(s2);
                let d2 = half + 1.5;
                let base2 = f2.pos + f2.right * d2 + Vec3::Y * (-0.05);
                lamp(&mut m, base2, -f2.right);
            }
        }
    }

    // ---- city skyline on the left shelf
    {
        let palette: [[f32; 4]; 6] = [
            rgba(0.21, 0.15, 0.36, 1.0),
            rgba(0.27, 0.16, 0.40, 1.0),
            rgba(0.16, 0.18, 0.38, 1.0),
            rgba(0.31, 0.18, 0.42, 1.0),
            rgba(0.18, 0.22, 0.40, 1.0),
            rgba(0.34, 0.20, 0.40, 1.0),
        ];
        for i in 0..30u32 {
            let s = 40.0 + i as f32 * 82.0 + (hash(i * 11 + 3) - 0.5) * 22.0;
            if s > track.length - 28.0 {
                break;
            }
            let f = track.frame(s);
            let base_y = f.pos.y + 0.26;
            let w = 9.0 + hash(i * 5 + 1) * 10.0;
            let dep = 9.0 + hash(i * 13 + 4) * 8.0;
            let h = 13.0 + hash(i * 7 + 2).powf(1.6) * 44.0;
            let d = -(half + 25.0 + hash(i * 17 + 6) * 22.0);
            let col = palette[(hash(i * 3 + 9) * 5.99) as usize];
            building(&mut m, &f, d, base_y, w, dep, h, col, i * 7 + 1);
            if hash(i * 23 + 5) > 0.4 {
                let d2 = (d - 12.0 - hash(i * 29 + 2) * 8.0).clamp(-(half + 48.0), -(half + 24.0));
                let w2 = 8.0 + hash(i * 31 + 3) * 8.0;
                let dep2 = 8.0 + hash(i * 37 + 4) * 6.0;
                let h2 = 11.0 + hash(i * 41 + 8).powf(1.4) * 30.0;
                let s2 = (s + 16.0 + hash(i * 43 + 1) * 20.0).min(track.length - 26.0);
                let f2 = track.frame(s2);
                let col2 = palette[(hash(i * 47 + 2) * 5.99) as usize];
                building(&mut m, &f2, d2, f2.pos.y + 0.26, w2, dep2, h2, col2, i * 13 + 5);
            }
        }
    }

    // ---- roadside neon billboards on the promenade
    {
        for i in 0..12u32 {
            let s = 118.0 + i as f32 * 206.0 + (hash(i * 17 + 3) - 0.5) * 36.0;
            if s > track.length - 30.0 {
                break;
            }
            let f = track.frame(s);
            billboard(&mut m, &f, -(half + 4.2), f.pos.y + 0.26, 11.0, 4.4, 5.6);
        }
    }

    // ---- distant mountains
    {
        let step = 130.0;
        let count = ((s_end + 100.0) / step) as u32;
        for i in 0..count {
            let s = i as f32 * step;
            let side = if i % 2 == 0 { -1.0f32 } else { 1.0f32 };
            let f = track.frame(s.min(track.length));
            let d = side * (130.0 + hash(i * 5 + 9) * 130.0);
            let base = f.pos + f.right * d + Vec3::Y * (-6.0);
            let r = 55.0 + hash(i * 3 + 1) * 55.0;
            let h = 36.0 + hash(i * 11 + 4) * 50.0;
            mountain(&mut m, base, r, h, i);
        }
    }

    // ---- start / finish arches
    arch(&mut m, &track.frame(0.0));
    arch(&mut m, &track.frame(track.length));

    m
}
