//! Procedural low-poly geometry. Everything is built on the CPU; the static
//! world becomes one vertex/index buffer, moving objects are merged each frame.

use glam::{Mat4, Vec3};
use virazh_sim::theme::{Biome, Theme};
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

fn c3(c: [f32; 3], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, 1.0]
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn frame_mat(f: &virazh_sim::Frame) -> Mat4 {
    Mat4::from_cols(
        f.right.extend(0.0),
        f.up.extend(0.0),
        f.tangent.extend(0.0),
        f.pos.extend(1.0),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Coast,
    City,
    Snow,
    Coral,
    Desert,
    Storm,
    Crystal,
    Harbor,
    Hills,
    Forest,
    Polar,
}

fn look_of(th: &Theme) -> Look {
    match th.biome {
        Biome::Coast if th.coral > 0.5 => Look::Coral,
        Biome::Coast => Look::Coast,
        Biome::City => Look::City,
        Biome::Snow if th.aurora > 1.0 => Look::Polar,
        Biome::Snow => Look::Snow,
        Biome::Desert => Look::Desert,
        Biome::Storm => Look::Storm,
        Biome::Crystal => Look::Crystal,
        Biome::Harbor => Look::Harbor,
        Biome::Hills => Look::Hills,
        Biome::Forest => Look::Forest,
    }
}

fn palm(mesh: &mut Mesh, base: Vec3, height: f32, seed: u32, th: &Theme) {
    let ang = hash(seed) * std::f32::consts::TAU;
    let bend_dir = Vec3::new(ang.cos(), 0.0, ang.sin());
    let bend = 0.45 + hash(seed + 5) * 1.1;
    let trunk = c3(mix3(th.rock, th.ground, 0.35), 1.15);
    let trunk_hi = c3(mix3(th.rock, th.ground_hi, 0.45), 1.25);
    let leaf_dark = c3(th.prop, 1.0);
    let leaf = c3(mix3(th.prop, th.prop_hi, 0.5), 1.0);
    let leaf_hi = c3(th.prop_hi, 1.05);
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

fn lamp(mesh: &mut Mesh, base: Vec3, toward_road: Vec3, th: &Theme) {
    let metal = c3(mix3(th.rock, th.building[0], 0.4), 0.75);
    let warm = mix3(th.sun_col, [1.0, 0.86, 0.58], 0.55);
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
    mesh.box_at(glow, Vec3::new(0.21, 0.05, 0.11), c3(warm, 1.0), 1.0, false);
}

fn mountain(mesh: &mut Mesh, base: Vec3, radius: f32, height: f32, seed: u32, th: &Theme, snow: bool) {
    let col = if seed % 2 == 0 { c3(mix3(th.rock, th.rock_hi, 0.3), 1.0) } else { c3(th.rock, 1.0) };
    let col_hi = c3(th.rock_hi, 1.05);
    let col_low = c3(th.rock, 0.7);
    let peak = base + Vec3::new((hash(seed) - 0.5) * radius * 0.5, height, (hash(seed + 1) - 0.5) * radius * 0.5);
    let sides = 6;
    let cap = [0.88, 0.92, 0.99, 1.0];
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
        let top_col = if snow { cap } else { c };
        mesh.tri(m0, m1, peak, n, top_col, 0.0, false);
        if snow {
            // snow band on the upper half of the face
            let s0 = m0.lerp(peak, 0.35);
            let s1 = m1.lerp(peak, 0.35);
            mesh.quad(m0, m1, s1, s0, n, cap, 0.0, false);
        }
    }
}

/// Rock cliff rising from the sea (kind 0, shaded).
fn cliff(mesh: &mut Mesh, base: Vec3, radius: f32, height: f32, seed: u32, th: &Theme, snow: bool) {
    let low = c3(th.rock, 0.85);
    let top = if snow { [0.86, 0.90, 0.98, 1.0] } else { c3(th.rock_hi, 1.0) };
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
fn building(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, w: f32, dep: f32, h: f32, col: [f32; 4], seed: u32, th: &Theme) {
    let r = hright(f);
    let fw = hfwd(f);
    let p0 = Vec3::new(f.pos.x, 0.0, f.pos.z);
    let c = p0 + r * d + Vec3::Y * base_y;
    let (hw, hd) = (w * 0.5, dep * 0.5);
    let p = |x: f32, y: f32, z: f32| c + r * x + Vec3::Y * y + fw * z;
    let uv_f = |u0: f32, v0: f32, u1: f32, v1: f32| [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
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
    let accents = [c3(th.neon_b, 1.0), c3(th.neon_a, 1.0), c3(mix3(th.sun_col, [1.0, 0.8, 0.4], 0.35), 1.05)];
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
        m.box_at(base_p + Vec3::Y * 2.4, Vec3::new(0.08, 2.4, 0.08), c3(th.rock, 0.8), 0.0, false);
        m.box_at(base_p + Vec3::Y * 4.95, Vec3::new(0.17, 0.17, 0.17), rgba(1.0, 0.16, 0.2, 1.0), 1.0, false);
    }
}

/// Roadside neon billboard facing the road.
fn billboard(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, w: f32, hh: f32, y_bottom: f32, th: &Theme) {
    let r = hright(f);
    let fw = hfwd(f);
    let base = Vec3::new(f.pos.x, 0.0, f.pos.z) + r * d + Vec3::Y * base_y;
    let to_road = -d.signum() * r;
    let post = c3(mix3(th.rock, th.building[0], 0.45), 0.8);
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
    let dark = c3(th.rock, 0.6);
    m.quad(
        cb + fw * hw - Vec3::Y * hh2, cb - fw * hw - Vec3::Y * hh2,
        cb - fw * hw + Vec3::Y * hh2, cb + fw * hw + Vec3::Y * hh2,
        -to_road, dark, 0.0, false,
    );
    // frame border sides (top/bottom/left/right) so the panel has thickness
    let th_g = Vec3::Y * 0.12;
    m.quad(a, b, b + th_g, a + th_g, to_road, dark, 0.0, false);
    m.quad(dd + th_g, cc + th_g, cc, dd, to_road, dark, 0.0, false);
}

fn arch(mesh: &mut Mesh, frame: &virazh_sim::Frame, th: &Theme) {
    let model = frame_mat(frame);
    let mut local = Mesh::new();
    let steel = c3(mix3(th.building[0], th.rock, 0.45), 0.6);
    let glow_a = c3(th.neon_a, 1.0);
    let glow_b = c3(th.neon_b, 1.0);
    let glow_c = c3(mix3(th.sun_col, [1.0, 0.82, 0.4], 0.4), 1.05);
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

fn cone(m: &mut Mesh, base: Vec3, r: f32, h: f32, col: [f32; 4], sides: usize) {
    let apex = base + Vec3::Y * h;
    for i in 0..sides {
        let a0 = i as f32 / sides as f32 * TAU_2;
        let a1 = (i + 1) as f32 / sides as f32 * TAU_2;
        let p0 = base + Vec3::new(a0.cos() * r, 0.0, a0.sin() * r);
        let p1 = base + Vec3::new(a1.cos() * r, 0.0, a1.sin() * r);
        let am = (a0 + a1) * 0.5;
        let n = Vec3::new(am.cos() * 0.4, 0.88, am.sin() * 0.4);
        m.tri(p0, p1, apex, n, col, 0.0, false);
    }
}

fn pine(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme, snow: bool) {
    let trunk = rgba(0.12, 0.075, 0.05, 1.0);
    m.box_at(base + Vec3::Y * (h * 0.14), Vec3::new(0.16, h * 0.14, 0.16), trunk, 0.0, false);
    let col = c3(th.prop, 1.0);
    let hi = c3(mix3(th.prop, th.prop_hi, 0.6), 1.0);
    let sc = rgba(0.88, 0.92, 1.0, 1.0);
    let tiers = 3;
    for k in 0..tiers {
        let t = k as f32 / tiers as f32;
        let y0 = base.y + h * (0.22 + t * 0.23);
        let r = h * (0.30 - t * 0.07) * (0.9 + hash(seed + k as u32) * 0.2);
        let th_ = h * (0.36 - t * 0.05);
        let c = if k % 2 == 0 { col } else { hi };
        cone(m, Vec3::new(base.x, y0, base.z), r, th_, c, 6);
        if snow {
            cone(m, Vec3::new(base.x, y0 + th_ * 0.52, base.z), r * 0.56, th_ * 0.5, sc, 6);
        }
    }
}

fn tree(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme) {
    let trunk = c3(mix3(th.rock, th.ground, 0.4), 1.0);
    m.box_at(base + Vec3::Y * (h * 0.2), Vec3::new(0.22, h * 0.2, 0.22), trunk, 0.0, false);
    let col = c3(th.prop, 1.0);
    let hi = c3(mix3(th.prop, th.prop_hi, 0.55), 1.0);
    let top = c3(th.prop_hi, 1.0);
    let r = h * (0.30 + hash(seed) * 0.08);
    let c0 = base + Vec3::new(0.0, h * 0.36, 0.0);
    cone(m, c0, r, h * 0.42, col, 6);
    cone(m, c0 + Vec3::new(r * 0.55, h * 0.06, r * 0.2), r * 0.72, h * 0.34, hi, 5);
    cone(m, c0 + Vec3::new(-r * 0.45, h * 0.01, -r * 0.25), r * 0.68, h * 0.32, hi, 5);
    cone(m, c0 + Vec3::new(0.0, h * 0.2, 0.0), r * 0.72, h * 0.36, top, 6);
}

fn bush(m: &mut Mesh, base: Vec3, s: f32, seed: u32, th: &Theme) {
    let col = if seed % 2 == 0 { c3(mix3(th.prop, th.prop_hi, 0.4), 1.0) } else { c3(th.prop, 1.15) };
    let hi = c3(mix3(th.prop, th.prop_hi, 0.75), 1.0);
    cone(m, base, s, s * 1.15, col, 5);
    cone(m, base + Vec3::new(s * 0.5, 0.0, s * 0.22), s * 0.68, s * 0.85, hi, 5);
    cone(m, base + Vec3::new(-s * 0.42, 0.0, -s * 0.18), s * 0.6, s * 0.7, col, 5);
}

fn cactus(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme) {
    let col = c3(mix3(th.prop, th.prop_hi, 0.35), 1.0);
    let hi = c3(th.prop_hi, 1.0);
    m.box_at(base + Vec3::Y * (h * 0.5), Vec3::new(0.36, h * 0.5, 0.36), col, 0.0, false);
    m.box_at(base + Vec3::Y * (h * 0.62), Vec3::new(0.2, h * 0.38, 0.2), hi, 0.0, false);
    if hash(seed) > 0.25 {
        let ay = base + Vec3::Y * (h * 0.42);
        let s = if hash(seed + 5) > 0.5 { 1.0 } else { -1.0 };
        m.box_at(ay + Vec3::new(s * 0.55, 0.0, 0.0), Vec3::new(0.46, 0.15, 0.15), col, 0.0, false);
        m.box_at(ay + Vec3::new(s * 0.92, 0.34, 0.0), Vec3::new(0.15, 0.44, 0.15), hi, 0.0, false);
        if hash(seed + 11) > 0.35 {
            m.box_at(ay + Vec3::new(-s * 0.5, 0.22, 0.0), Vec3::new(0.4, 0.13, 0.13), col, 0.0, false);
            m.box_at(ay + Vec3::new(-s * 0.82, 0.52, 0.0), Vec3::new(0.13, 0.38, 0.13), hi, 0.0, false);
        }
    }
}

fn mesa(m: &mut Mesh, base: Vec3, r: f32, h: f32, seed: u32, th: &Theme, snow: bool) {
    let low = c3(mix3(th.rock, th.ground, 0.25), 1.0);
    let mid = c3(mix3(th.rock, th.rock_hi, 0.55), 1.0);
    let top = if snow { [0.86, 0.9, 0.98, 1.0] } else { c3(mix3(th.rock_hi, th.ground_hi, 0.35), 1.0) };
    let sides = 7;
    let mut r0v = Vec::new();
    let mut r1v = Vec::new();
    let mut r2v = Vec::new();
    for i in 0..sides {
        let a = i as f32 / sides as f32 * TAU_2 + seed as f32 * 0.5;
        let j0 = 0.9 + hash(seed + i as u32) * 0.25;
        let j1 = 0.8 + hash(seed + i as u32 + 5) * 0.2;
        r0v.push(base + Vec3::new(a.cos() * r * j0, -1.0, a.sin() * r * j0));
        r1v.push(base + Vec3::new(a.cos() * r * j1, h * 0.72, a.sin() * r * j1));
        r2v.push(base + Vec3::new(a.cos() * r * 0.58 * j1, h, a.sin() * r * 0.58 * j1));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        let n = Vec3::new(r0v[i].x + r0v[j].x - 2.0 * base.x, 0.5 * r, r0v[i].z + r0v[j].z - 2.0 * base.z);
        m.quad(r0v[i], r0v[j], r1v[j], r1v[i], n, mid, 0.0, false);
        m.quad(r1v[i], r1v[j], r2v[j], r2v[i], n, low, 0.0, false);
        let c = base + Vec3::Y * h;
        m.tri(c, r2v[i], r2v[j], Vec3::Y, top, 0.0, false);
    }
}

fn crystal(m: &mut Mesh, base: Vec3, s: f32, seed: u32, th: &Theme) {
    let cols = [c3(th.prop_hi, 1.0), c3(th.neon_a, 1.0), c3(th.neon_b, 1.0)];
    for k in 0..3u32 {
        let a = hash(seed + k * 3) * TAU_2;
        let off = s * 0.45 * hash(seed + k * 7 + 1);
        let dx = a.cos() * off;
        let dz = a.sin() * off;
        let hh = s * (1.1 + hash(seed + k * 5 + 2) * 1.3);
        let rr = s * (0.26 + hash(seed + k * 11 + 4) * 0.14);
        let col = cols[((seed as usize + k as usize) % 3)];
        cone(m, Vec3::new(base.x + dx, base.y, base.z + dz), rr, hh, col, 5);
        let top = Vec3::new(base.x + dx, base.y + hh, base.z + dz);
        // small tip highlight
        cone(m, top - Vec3::Y * 0.01, rr * 0.3, 0.35, c3(mix3(th.prop_hi, [1.0, 1.0, 1.0], 0.4), 1.0), 4);
    }
}

fn coral(m: &mut Mesh, base: Vec3, s: f32, seed: u32, th: &Theme) {
    let cols = [
        c3(mix3(th.water_s, [1.0, 0.45, 0.35], 0.6), 1.25),
        c3(th.neon_a, 1.05),
        c3(mix3(th.sun_col, [1.0, 0.7, 0.35], 0.4), 1.15),
    ];
    for k in 0..3u32 {
        let a = hash(seed + k * 5) * TAU_2;
        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * (s * 0.5 * hash(seed + k * 3 + 1));
        let c = cols[((seed as usize + k as usize) * 2) % 3];
        m.box_at(base + Vec3::Y * (s * 0.38) + lean * 0.5, Vec3::new(s * 0.15, s * 0.38, s * 0.15), c, 0.0, false);
        m.box_at(base + Vec3::Y * (s * 0.78) + lean, Vec3::new(s * 0.3, s * 0.14, s * 0.3), c, 0.0, false);
    }
}

fn turbine(m: &mut Mesh, base: Vec3, h: f32, spin: f32, th: &Theme) {
    let white = c3(mix3([0.86, 0.88, 0.92], th.sun_col, 0.15), 1.0);
    m.box_at(base + Vec3::Y * (h * 0.5), Vec3::new(0.16, h * 0.5, 0.16), white, 0.0, false);
    let hub = base + Vec3::Y * h + Vec3::Z * 0.3;
    m.box_at(hub, Vec3::new(0.24, 0.24, 0.5), white, 0.0, false);
    for k in 0..3 {
        let a = spin + k as f32 * TAU_2 / 3.0;
        let dir = Vec3::new(a.cos(), a.sin(), 0.0);
        let side = Vec3::new(-a.sin(), a.cos(), 0.0) * (h * 0.032);
        let p0 = hub + Vec3::Z * 0.25;
        let p1 = p0 + dir * (h * 0.46);
        m.quad(p0 - side, p0 + side, p1 + side * 0.3, p1 - side * 0.3, Vec3::Z, white, 0.0, false);
        m.quad(p1 - side * 0.3, p1 + side * 0.3, p0 + side, p0 - side, Vec3::NEG_Z, white, 0.0, false);
    }
}

fn lighthouse(m: &mut Mesh, base: Vec3, h: f32, th: &Theme) {
    let white = rgba(0.9, 0.9, 0.94, 1.0);
    let red = c3(th.neon_a, 0.95);
    let stone = c3(th.rock, 0.75);
    for k in 0..4 {
        let t0 = k as f32 / 4.0;
        let w = 1.65 - t0 * 0.55;
        let col = if k % 2 == 0 { white } else { red };
        m.box_at(base + Vec3::Y * (h * (t0 + 0.125)), Vec3::new(w, h * 0.125, w), col, 0.0, false);
    }
    let top = base + Vec3::Y * h;
    m.box_at(top + Vec3::Y * 0.25, Vec3::new(1.4, 0.25, 1.4), stone, 0.0, false);
    m.box_at(top + Vec3::Y * 1.15, Vec3::new(0.85, 0.7, 0.85), rgba(1.0, 0.88, 0.55, 1.0), 1.0, false);
    cone(m, top + Vec3::Y * 1.8, 1.3, 1.2, c3(th.rock, 0.8), 6);
}

fn road_box(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, y: f32, half: Vec3, col: [f32; 4], kind: f32) {
    let mut local = Mesh::new();
    local.box_at(Vec3::ZERO, half, col, kind, false);
    let model = frame_mat(f) * Mat4::from_translation(Vec3::new(d, y, 0.0));
    m.append(&local, &model, None);
}

fn crane(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, h: f32, th: &Theme) {
    let mut l = Mesh::new();
    let c = c3(th.accent, 0.92);
    let dark = c3(th.rock, 0.75);
    for z in [-4.0f32, 4.0] {
        for x in [-2.4f32, 2.4] {
            l.box_at(Vec3::new(x, h * 0.5, z), Vec3::new(0.32, h * 0.5, 0.32), dark, 0.0, false);
        }
        l.box_at(Vec3::new(0.0, h, z), Vec3::new(3.0, 0.3, 0.36), c, 0.0, false);
        l.box_at(Vec3::new(0.0, h * 0.45, z), Vec3::new(2.6, 0.16, 0.24), c, 0.0, false);
    }
    for x in [-2.4f32, 2.4] {
        l.box_at(Vec3::new(x, h, 0.0), Vec3::new(0.3, 0.3, 4.2), c, 0.0, false);
    }
    let dir = if d < 0.0 { 1.0f32 } else { -1.0 };
    l.box_at(Vec3::new(dir * 7.0, h + 0.6, 0.0), Vec3::new(8.0, 0.24, 0.4), c, 0.0, false);
    l.box_at(Vec3::new(dir * 13.0, h - 1.6, 0.0), Vec3::new(0.12, 2.0, 0.12), dark, 0.0, false);
    l.box_at(Vec3::new(dir * 13.0, h - 3.8, 0.0), Vec3::new(1.4, 0.5, 0.8), dark, 0.0, false);
    l.box_at(Vec3::new(0.0, h + 1.9, 0.0), Vec3::new(0.2, 1.5, 0.2), c, 0.0, false);
    let model = frame_mat(f) * Mat4::from_translation(Vec3::new(d, base_y, 0.0));
    m.append(&l, &model, None);
}

fn shelf_profile(half: f32, th: &Theme, city: bool) -> Vec<(f32, f32, [f32; 4])> {
    let g0 = c3(th.ground, 1.0);
    let g1 = c3(th.ground_hi, 1.0);
    let edge = c3(mix3(th.ground_hi, th.building[1], 0.35), 1.0);
    let mid = c3(mix3(th.ground, th.building[0], if city { 0.35 } else { 0.12 }), 1.0);
    let mid_d = c3(mix3(th.building[0], th.rock, 0.35), 0.95);
    let ground = c3(mix3(mix3(th.ground, th.rock, 0.3), th.building[0], if city { 0.35 } else { 0.08 }), 0.85);
    let deep = c3(th.rock, 0.45);
    if city {
        vec![
            (half, 0.0, g0),
            (half + 1.8, -0.05, g1),
            (half + 2.6, 0.20, edge),
            (half + 10.2, 0.20, mid),
            (half + 11.4, 0.32, mid_d),
            (half + 58.0, 0.32, ground),
            (half + 61.0, -6.0, deep),
        ]
    } else {
        vec![
            (half, 0.0, g0),
            (half + 3.0, -0.12, g1),
            (half + 24.0, 0.06, mid),
            (half + 58.0, 0.0, ground),
            (half + 63.0, -6.0, deep),
        ]
    }
}

fn natural_profile(half: f32, th: &Theme, shallow: bool) -> Vec<(f32, f32, [f32; 4])> {
    let sand = c3(th.ground, 1.0);
    let sand_mid = c3(mix3(th.ground, th.ground_hi, 0.55), 1.0);
    let wet = c3(mix3(th.ground, th.rock, 0.5), 1.0);
    let rock_dark = c3(th.rock, 0.85);
    let deep = c3(th.rock, 0.5);
    if shallow {
        vec![
            (half, 0.0, sand),
            (half + 2.6, -0.15, sand_mid),
            (half + 9.0, -0.7, sand),
            (half + 16.0, -1.7, wet),
            (half + 27.0, -6.0, deep),
        ]
    } else {
        vec![
            (half, 0.0, sand),
            (half + 3.0, -0.25, sand_mid),
            (half + 8.0, -1.35, sand),
            (half + 10.5, -2.6, wet),
            (half + 12.5, -6.0, rock_dark),
        ]
    }
}

/// Builds the static world for a track following its theme / biome.
pub fn build_world(track: &Track) -> Mesh {
    let mut m = Mesh::new();
    let th = &track.theme;
    let look = look_of(th);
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
                color: c3(th.water_d, 1.0),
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

    // ---- embankments: shelf on city/industrial sides, natural drop elsewhere
    let (left_shelf, right_shelf) = match look {
        Look::Coast | Look::Harbor => (true, false),
        Look::City => (true, true),
        Look::Snow | Look::Polar | Look::Coral | Look::Storm | Look::Crystal => (false, false),
        Look::Desert | Look::Hills | Look::Forest => (true, true),
    };
    {
        let step = 4.0;
        let n_rows = ((s_end + 40.0) / step).ceil() as usize + 1;
        let cityish = matches!(look, Look::Coast | Look::City | Look::Harbor);
        let shallow = look == Look::Coral;
        for side in [-1.0f32, 1.0] {
            let shelf = if side < 0.0 { left_shelf } else { right_shelf };
            let prof = if shelf { shelf_profile(half, th, cityish) } else { natural_profile(half, th, shallow) };
            let base = m.verts.len() as u32;
            let rw = prof.len() as u32;
            for row in 0..n_rows {
                let s = -40.0 + row as f32 * step;
                let f = track.frame(s);
                for (off, drop, c) in &prof {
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
        let rail_col = c3(mix3(th.rock_hi, [0.8, 0.8, 0.86], 0.55), 1.0);
        let post_col = c3(mix3(th.rock, th.building[0], 0.4), 0.85);
        let refl = c3(mix3(th.sun_col, th.neon_a, 0.35), 1.05);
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
                let th_v = inward * 0.16;
                m.quad(t0, t1, u1, u0, inward, rail_col, 0.3, false);
                m.quad(u0, u1, u1 - th_v, u0 - th_v, Vec3::Y, rail_col, 0.35, false);
                m.quad(u1 - th_v, u0 - th_v, t0 - th_v, t1 - th_v, -inward, rail_col, 0.15, false);
                let pc = b0 + Vec3::Y * 0.36 - inward * 0.08;
                m.box_at(pc, Vec3::new(0.07, 0.36, 0.07), post_col, 0.0, false);
                if i % 2 == 0 {
                    let rc = b0 + Vec3::Y * 0.57 + inward * 0.02;
                    m.box_at(rc, Vec3::new(0.11, 0.045, 0.02), refl, 1.0, false);
                }
            }
        }
    }

    // ---- rock cliffs / islets off natural coasts
    let has_cliffs = matches!(look, Look::Coast | Look::Coral | Look::Harbor | Look::Snow | Look::Polar | Look::Storm | Look::Crystal);
    let snowy = matches!(look, Look::Snow | Look::Polar);
    if has_cliffs {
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
                cliff(&mut m, base, r, h, i * 19 + 5, th, snowy);
                if hash(i * 17 + 3) > 0.45 {
                    let d2 = d + r * 1.5 + 2.0;
                    let p2 = f.pos + f.right * d2 - f.tangent * 3.0;
                    let base2 = Vec3::new(p2.x, -6.0, p2.z);
                    cliff(&mut m, base2, r * 0.65, h * 0.6, i * 23 + 9, th, snowy);
                }
                if h > 9.0 && hash(i * 29 + 4) > 0.3 {
                    let pc = Vec3::new(base.x, -6.0 + h * 0.55, base.z);
                    match look {
                        Look::Coast | Look::Coral | Look::Harbor => palm(&mut m, pc, 4.4 + hash(i * 3 + 7) * 1.8, i * 31 + 2, th),
                        Look::Snow | Look::Polar | Look::Storm => pine(&mut m, pc, 4.5 + hash(i * 3 + 7) * 2.0, i * 31 + 2, th, snowy),
                        Look::Crystal => crystal(&mut m, pc, 2.6 + hash(i * 3 + 7) * 1.2, i * 31 + 2, th),
                        _ => {}
                    }
                }
            }
            s += 52.0 + hash(i * 3 + 1) * 26.0;
            i += 1;
        }
    }

    // ---- palms (tropical coast / coral lagoon / harbor)
    if matches!(look, Look::Coast | Look::Coral | Look::Harbor) {
        let right_off = if look == Look::Coral { 5.6 } else { 5.4 };
        let step = if look == Look::Harbor { 46.0 } else { 27.0 } * if look == Look::Coral { 0.82 } else { 1.0 };
        let count = (s_end / step) as u32;
        for i in 0..count {
            let s = 8.0 + i as f32 * step + (hash(i * 7 + 1) - 0.5) * 8.0;
            let f = track.frame(s);
            let d = half + right_off + hash(i * 13 + 5) * 3.4;
            let base = f.pos + f.right * d + Vec3::Y * (-0.5);
            let h = 5.8 + hash(i * 3 + 2) * 2.8;
            palm(&mut m, base, h, i * 17 + 3, th);
            if hash(i * 37 + 9) > 0.58 {
                let base2 = base + f.tangent * 1.6 + f.right * 0.9 + Vec3::Y * (-0.1);
                palm(&mut m, base2, 3.8 + hash(i * 5 + 2) * 1.6, i * 41 + 7, th);
            }
        }
        // left side: promenade on coast / harbor shelf, natural shore on coral
        let step2 = if look == Look::Harbor { 58.0 } else if look == Look::Coral { 31.0 } else { 37.0 };
        let count2 = (s_end / step2) as u32;
        for i in 0..count2 {
            let s = 22.0 + i as f32 * step2 + (hash(i * 19 + 3) - 0.5) * 10.0;
            let f = track.frame(s);
            let (d, y) = if look == Look::Coral {
                (-(half + 5.2 + hash(i * 11 + 7) * 3.0), -0.45)
            } else if look == Look::Harbor {
                (-(half + 6.0 + hash(i * 11 + 7) * 3.0), 0.2)
            } else {
                (-(half + 5.8 + hash(i * 11 + 7) * 2.8), 0.2)
            };
            let base = f.pos + f.right * d + Vec3::Y * y;
            let h = 4.6 + hash(i * 5 + 4) * 2.3;
            palm(&mut m, base, h, i * 23 + 11, th);
        }
    }

    // ---- coral reef clusters (Coral lagoon shallows)
    if look == Look::Coral {
        let step = 15.0f32;
        let count = (s_end / step) as u32;
        for i in 0..count {
            let s = 6.0 + i as f32 * step + (hash(i * 7 + 2) - 0.5) * 6.0;
            let f = track.frame(s);
            let d = half + 5.5 + hash(i * 11 + 5) * 7.0;
            let p = f.pos + f.right * d;
            let base = Vec3::new(p.x, -1.15, p.z);
            let sc = 1.3 + hash(i * 13 + 3) * 1.6;
            coral(&mut m, base, sc, i * 19 + 1, th);
            if hash(i * 17 + 7) > 0.5 {
                let p2 = f.pos + f.right * (d + 3.4) - f.tangent * 2.0;
                coral(&mut m, Vec3::new(p2.x, -1.7, p2.z), sc * 0.7, i * 23 + 5, th);
            }
        }
    }

    // ---- pines (snow, polar, storm, forest, sparse hills)
    let pine_density = match look {
        Look::Snow | Look::Polar | Look::Forest => 1.0f32,
        Look::Storm => 0.75,
        Look::Hills => 0.28,
        _ => 0.0,
    };
    if pine_density > 0.0 {
        let step = 22.0f32;
        let count = (s_end / step) as u32;
        for side in [-1.0f32, 1.0] {
            let shelf = if side < 0.0 { left_shelf } else { right_shelf };
            for i in 0..count {
                if hash(i * 29 + if side < 0.0 { 1 } else { 2 }) > pine_density * 0.86 + 0.1 {
                    continue;
                }
                let s = 6.0 + i as f32 * step + (hash(i * 7 + 3) - 0.5) * 12.0;
                let f = track.frame(s);
                let (off, y, h): (f32, f32, f32) = if shelf {
                    (half + 6.0 + hash(i * 13 + 5 + (side > 0.0) as u32) * 28.0, 0.16, 6.5 + hash(i * 3 + 2) * 5.5)
                } else {
                    let o = half + 4.6 + hash(i * 13 + 5) * 5.2;
                    (o, -0.32 - (o - half - 3.0) * 0.16, 5.4 + hash(i * 3 + 2) * 4.8)
                };
                let base = f.pos + f.right * (side * off) + Vec3::Y * y;
                pine(&mut m, base, h, i * 17 + 3 + if side > 0.0 { 101 } else { 0 }, th, snowy && look == Look::Polar);
                if hash(i * 37 + 9) > 0.62 {
                    let b2 = base + f.tangent * 2.2 + f.right * (side * 1.6) + Vec3::Y * (-0.15);
                    pine(&mut m, b2, h * 0.62, i * 41 + 7, th, snowy && look == Look::Polar);
                }
            }
        }
    }

    // ---- deciduous trees, bushes, cacti
    if matches!(look, Look::Hills | Look::Forest | Look::Storm) {
        let density = match look { Look::Hills => 0.8, Look::Forest => 0.45, _ => 0.3 };
        let step = 25.0f32;
        let count = (s_end / step) as u32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 4 } else { 8 }) > density {
                    continue;
                }
                let s = 10.0 + i as f32 * step + (hash(i * 17 + 1) - 0.5) * 14.0;
                let f = track.frame(s);
                let shelf = if side < 0.0 { left_shelf } else { right_shelf };
                let off = if shelf { half + 5.5 + hash(i * 13 + 7) * 26.0 } else { half + 4.4 + hash(i * 13 + 7) * 5.0 };
                let y = if shelf { 0.16 } else { -0.32 - (off - half - 3.0) * 0.16 };
                let base = f.pos + f.right * (side * off) + Vec3::Y * y;
                if hash(i * 3 + 2) > 0.35 {
                    tree(&mut m, base, 5.8 + hash(i * 5 + 4) * 4.4, i * 19 + 3, th);
                } else {
                    bush(&mut m, base, 1.6 + hash(i * 7 + 2) * 1.4, i * 23 + 5, th);
                }
            }
        }
    }
    if look == Look::Desert {
        let step = 29.0f32;
        let count = (s_end / step) as u32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 3 } else { 7 }) > 0.62 {
                    continue;
                }
                let s = 9.0 + i as f32 * step + (hash(i * 17 + 1) - 0.5) * 14.0;
                let f = track.frame(s);
                let off = half + 6.0 + hash(i * 13 + 7) * 24.0;
                let base = f.pos + f.right * (side * off) + Vec3::Y * 0.14;
                if hash(i * 3 + 2) > 0.3 {
                    cactus(&mut m, base, 2.6 + hash(i * 5 + 4) * 2.2, i * 19 + 3, th);
                } else {
                    bush(&mut m, base, 1.2 + hash(i * 7 + 2) * 0.9, i * 23 + 5, th);
                }
            }
        }
    }
    if look == Look::Hills {
        let step = 33.0f32;
        let count = (s_end / step) as u32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 41 + if side < 0.0 { 2 } else { 6 }) > 0.5 {
                    continue;
                }
                let s = 14.0 + i as f32 * step + (hash(i * 19 + 1) - 0.5) * 16.0;
                let f = track.frame(s);
                let off = half + 22.0 + hash(i * 11 + 7) * 26.0;
                let base = f.pos + f.right * (side * off) + Vec3::Y * 0.2;
                bush(&mut m, base, 1.8 + hash(i * 7 + 2) * 1.6, i * 23 + 5, th);
            }
        }
    }

    // ---- crystal formations (Crystal fields)
    if look == Look::Crystal {
        let step = 17.0f32;
        let count = (s_end / step) as u32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 5 } else { 9 }) > 0.72 {
                    continue;
                }
                let s = 8.0 + i as f32 * step + (hash(i * 17 + 1) - 0.5) * 9.0;
                let f = track.frame(s);
                let off = half + 5.2 + hash(i * 13 + 7) * 7.5;
                let y = -0.35 - (off - half - 3.0) * 0.16;
                let base = f.pos + f.right * (side * off) + Vec3::Y * y;
                crystal(&mut m, base, 1.8 + hash(i * 5 + 4) * 2.4, i * 19 + 3 + if side > 0.0 { 51 } else { 0 }, th);
            }
        }
    }

    // ---- street lamps
    {
        let step = match look { Look::Hills | Look::Forest => 58.0f32, _ => 44.0 };
        let count = (s_end / step) as u32;
        for i in 0..count {
            let s = 24.0 + i as f32 * step;
            let f = track.frame(s);
            if left_shelf {
                let d = -(half + 2.5);
                let base = f.pos + f.right * d + Vec3::Y * 0.2;
                lamp(&mut m, base, f.right, th);
            }
            if i % 2 == 1 {
                let s2 = s + step * 0.5;
                let f2 = track.frame(s2);
                let d2 = half + (if right_shelf { 2.5 } else { 1.5 });
                let base2 = f2.pos + f2.right * d2 + Vec3::Y * (if right_shelf { 0.2 } else { -0.05 });
                lamp(&mut m, base2, -f2.right, th);
            }
        }
    }

    // ---- city skyline / industrial warehouses / hill cabins
    {
        let palette: [[f32; 4]; 6] = [
            c3(th.building[0], 1.0),
            c3(th.building[1], 1.0),
            c3(th.building[2], 1.0),
            c3(mix3(th.building[0], th.neon_a, 0.12), 1.0),
            c3(mix3(th.building[1], th.neon_b, 0.1), 1.0),
            c3(mix3(th.building[2], th.ground, 0.14), 1.0),
        ];
        let b_sides: &[f32] = match look {
            Look::Coast | Look::Harbor => &[-1.0],
            Look::City | Look::Hills | Look::Forest | Look::Storm => &[-1.0, 1.0],
            _ => &[],
        };
        for (si, &side) in b_sides.iter().enumerate() {
            let idx = si as u32;
            let (step, base_off, spread, hmin, hmax, ware): (f32, f32, f32, f32, f32, bool) = match look {
                Look::Coast => (82.0, 25.0, 22.0, 13.0, 57.0, false),
                Look::City => (58.0, 17.0, 24.0, 16.0, 74.0, false),
                Look::Harbor => (78.0, 24.0, 14.0, 8.0, 15.0, true),
                Look::Hills => (150.0, 22.0, 24.0, 4.5, 8.0, false),
                Look::Forest => (190.0, 22.0, 26.0, 4.0, 7.0, false),
                _ => (150.0, 20.0, 24.0, 7.0, 13.0, true),
            };
            let count = ((track.length - 30.0) / step) as u32;
            for i in 0..count {
                let seed = i * 11 + idx * 97 + 5;
                let s = 30.0 + i as f32 * step + (hash(i * 11 + 3 + idx) - 0.5) * step * 0.3;
                if s > track.length - 26.0 {
                    break;
                }
                let f = track.frame(s);
                let base_y = f.pos.y + 0.26;
                let small = matches!(look, Look::Hills | Look::Forest);
                let w = if ware { 14.0 + hash(i * 5 + 1 + idx) * 8.0 } else if small { 6.5 + hash(i * 5 + 1 + idx) * 4.0 } else { 9.0 + hash(i * 5 + 1 + idx) * 11.0 };
                let dep = if ware { 9.0 + hash(i * 13 + 4 + idx) * 5.0 } else if small { 5.5 + hash(i * 13 + 4 + idx) * 3.0 } else { 9.0 + hash(i * 13 + 4 + idx) * 8.0 };
                let h = if look == Look::Coast || look == Look::City {
                    hmin + hash(i * 7 + 2 + idx).powf(1.6) * (hmax - hmin)
                } else {
                    hmin + hash(i * 7 + 2 + idx) * (hmax - hmin)
                };
                let d = side * (half + base_off + hash(i * 17 + 6 + idx) * spread);
                let col = palette[((hash(i * 3 + 9 + idx) * 5.99) as usize) % 6];
                building(&mut m, &f, d, base_y, w, dep, h, col, seed, th);
                if matches!(look, Look::Coast | Look::City | Look::Harbor) && hash(i * 23 + 5 + idx) > 0.45 {
                    let mut d2 = side * (half + base_off + spread + 10.0 + hash(i * 29 + 2 + idx) * 12.0);
                    if d2.abs() > half + 53.0 {
                        d2 = side * (half + 53.0);
                    }
                    let w2 = if ware { 16.0 + hash(i * 31 + 3 + idx) * 8.0 } else { 8.0 + hash(i * 31 + 3 + idx) * 8.0 };
                    let dep2 = if ware { 8.0 + hash(i * 37 + 4 + idx) * 4.0 } else { 8.0 + hash(i * 37 + 4 + idx) * 6.0 };
                    let h2 = if ware {
                        7.0 + hash(i * 41 + 8 + idx) * 7.0
                    } else if look == Look::Coast {
                        11.0 + hash(i * 41 + 8 + idx).powf(1.4) * 30.0
                    } else {
                        14.0 + hash(i * 41 + 8 + idx).powf(1.4) * 50.0
                    };
                    let s2 = (s + step * 0.35 + hash(i * 43 + 1 + idx) * step * 0.25).min(track.length - 24.0);
                    let f2 = track.frame(s2);
                    let col2 = palette[((hash(i * 47 + 2 + idx) * 5.99) as usize) % 6];
                    building(&mut m, &f2, d2, f2.pos.y + 0.26, w2, dep2, h2, col2, seed + 5, th);
                }
            }
        }
    }

    // ---- harbor containers + cranes
    if look == Look::Harbor {
        let cols = [
            c3(th.neon_a, 0.72),
            c3(th.neon_b, 0.68),
            c3(mix3(th.sun_col, [1.0, 0.8, 0.5], 0.3), 0.85),
            c3(th.accent, 0.78),
            c3(th.building[2], 1.15),
        ];
        for i in 0..16u32 {
            let s = 60.0 + i as f32 * 140.0 + hash(i * 7 + 1) * 40.0;
            if s > track.length - 40.0 {
                break;
            }
            let f = track.frame(s);
            for row in 0..3u32 {
                let d = -(half + 9.5 + row as f32 * 3.7 + hash(i * 11 + row) * 1.1);
                let col = cols[((i as usize + row as usize) * 3 + 1) % cols.len()];
                road_box(&mut m, &f, d, f.pos.y + 1.55, Vec3::new(1.65, 1.35, 6.2), col, 0.0);
                if hash(i * 13 + row) > 0.5 {
                    let col2 = cols[((i as usize + row as usize) * 5 + 2) % cols.len()];
                    road_box(&mut m, &f, d, f.pos.y + 4.25, Vec3::new(1.65, 1.35, 6.0), col2, 0.0);
                }
            }
        }
        for i in 0..6u32 {
            let s = 120.0 + i as f32 * 360.0;
            if s > track.length - 60.0 {
                break;
            }
            crane(&mut m, &track.frame(s), -(half + 21.0), 0.4, 24.0 + hash(i * 3 + 1) * 8.0, th);
        }
    }

    // ---- lighthouses on rock outcrops
    if matches!(look, Look::Coast | Look::Harbor | Look::Snow | Look::Polar) {
        for (i, frac) in [0.28f32, 0.68].iter().enumerate() {
            let f = track.frame(track.length * frac);
            let d = half + 34.0 + i as f32 * 6.0;
            let p = f.pos + f.right * d;
            let base = Vec3::new(p.x, -6.0, p.z);
            cliff(&mut m, base, 9.0, 15.0, 31 + i as u32 * 7, th, snowy);
            let top = Vec3::new(p.x, -6.0 + 15.0 * 0.55, p.z);
            lighthouse(&mut m, top, 15.0, th);
        }
    }

    // ---- wind turbines on the hills
    if look == Look::Hills {
        for i in 0..7u32 {
            let s = 180.0 + i as f32 * 360.0;
            if s > track.length - 50.0 {
                break;
            }
            let f = track.frame(s);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let d = side * (half + 72.0 + hash(i * 7 + 2) * 22.0);
            let p = f.pos + f.right * d;
            turbine(&mut m, Vec3::new(p.x, 0.4, p.z), 26.0 + hash(i * 5 + 4) * 8.0, hash(i * 3 + 1) * TAU_2, th);
        }
    }

    // ---- roadside neon billboards
    {
        let bb_sides: &[(f32, f32)] = match look {
            Look::Coast => &[(-1.0, half + 4.2)],
            Look::City => &[(-1.0, half + 4.0), (1.0, half + 4.0)],
            Look::Harbor | Look::Desert | Look::Storm | Look::Hills => &[(-1.0, half + 4.2)],
            _ => &[],
        };
        for (bi, &(side, off)) in bb_sides.iter().enumerate() {
            for i in 0..12u32 {
                let s = 118.0 + i as f32 * 206.0 + (hash(i * 17 + 3 + bi as u32 * 53) - 0.5) * 36.0;
                if s > track.length - 30.0 {
                    break;
                }
                let f = track.frame(s);
                billboard(&mut m, &f, side * off, f.pos.y + if side < 0.0 && look != Look::City { 0.26 } else { 0.2 }, 11.0, 4.4, 5.6, th);
            }
        }
    }

    // ---- distant landforms
    if look == Look::Desert {
        let step = 150.0;
        let count = ((s_end + 100.0) / step) as u32;
        for i in 0..count {
            let s = i as f32 * step;
            let side = if i % 2 == 0 { -1.0f32 } else { 1.0f32 };
            let f = track.frame(s.min(track.length));
            let d = side * (95.0 + hash(i * 5 + 9) * 110.0);
            let base = f.pos + f.right * d + Vec3::Y * (-6.0);
            let r = 32.0 + hash(i * 3 + 1) * 34.0;
            let h = 26.0 + hash(i * 11 + 4) * 46.0;
            mesa(&mut m, base, r, h, i * 7 + 3, th, false);
            if hash(i * 13 + 2) > 0.5 {
                mesa(&mut m, base + Vec3::new(18.0, 0.0, 12.0), r * 0.6, h * 0.7, i * 11 + 5, th, false);
            }
        }
    } else {
        let step = if look == Look::City { 175.0 } else if look == Look::Hills { 115.0 } else { 130.0 };
        let count = ((s_end + 100.0) / step) as u32;
        let snow_caps = snowy;
        for i in 0..count {
            let s = i as f32 * step;
            let side = if i % 2 == 0 { -1.0f32 } else { 1.0f32 };
            let f = track.frame(s.min(track.length));
            let d = side * (130.0 + hash(i * 5 + 9) * 130.0);
            let base = f.pos + f.right * d + Vec3::Y * (-6.0);
            let r = 55.0 + hash(i * 3 + 1) * 55.0;
            let h = (36.0 + hash(i * 11 + 4) * 50.0) * if look == Look::Hills { 0.6 } else { 1.0 };
            if look == Look::Hills {
                // rolling green hills close to the track instead of rocky peaks
                let base2 = f.pos + f.right * (side * (75.0 + hash(i * 7 + 2) * 45.0)) + Vec3::Y * (-2.0);
                mountain(&mut m, base2, 34.0 + hash(i * 13 + 5) * 26.0, 20.0 + hash(i * 17 + 8) * 22.0, i + 3, th, false);
            }
            mountain(&mut m, base, r, h, i, th, snow_caps && hash(i * 7 + 3) > 0.25);
        }
        if look == Look::City || look == Look::Crystal {
            // extra mid-distance silhouettes for skyline depth
            for i in 0..8u32 {
                let s = 140.0 + i as f32 * 260.0;
                if s > track.length - 40.0 {
                    break;
                }
                let f = track.frame(s);
                let side = if i % 2 == 0 { -1.0f32 } else { 1.0f32 };
                let d = side * (half + 86.0 + hash(i * 5 + 1) * 40.0);
                let base = f.pos + f.right * d + Vec3::Y * (-6.0);
                if look == Look::Crystal {
                    crystal(&mut m, base + Vec3::Y * 4.0, 12.0 + hash(i * 3 + 2) * 10.0, i * 9 + 2, th);
                } else {
                    mesa(&mut m, base, 26.0 + hash(i * 3 + 1) * 18.0, 30.0 + hash(i * 11 + 4) * 40.0, i * 5 + 3, th, false);
                }
            }
        }
    }

    // ---- start / finish arches
    arch(&mut m, &track.frame(0.0), th);
    arch(&mut m, &track.frame(track.length), th);

    m
}
