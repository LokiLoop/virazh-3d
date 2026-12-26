//! Procedural low-poly geometry. Everything is built on the CPU; the static
//! world becomes one vertex/index buffer, moving objects are merged each frame.

use crate::props;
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
pub const TERRAIN_KIND: f32 = -6.0;
pub const ROCK_KIND: f32 = -7.0;
pub const FOLIAGE_KIND: f32 = -8.0;
pub const PROP_KIND: f32 = -9.0;
pub const GLASS_KIND: f32 = -10.0;
pub const EMIT_KIND: f32 = -11.0;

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

    /// Quad with per-vertex normals and colours (smooth-shaded natural surfaces).
    pub fn quad_n(&mut self, pts: [Vec3; 4], normals: [Vec3; 4], colors: [[f32; 4]; 4], kind: f32) {
        let base = self.verts.len() as u32;
        for i in 0..4 {
            self.verts.push(Vertex {
                pos: pts[i].to_array(),
                normal: normals[i].normalize_or_zero().to_array(),
                color: colors[i],
                uv: [0.0, 0.0],
                kind,
            });
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Triangle with per-vertex normals and colours.
    pub fn tri_n(&mut self, a: Vec3, b: Vec3, c: Vec3, na: Vec3, nb: Vec3, nc: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4], kind: f32) {
        let base = self.verts.len() as u32;
        for (p, n, col) in [(a, na, ca), (b, nb, cb), (c, nc, cc)] {
            self.verts.push(Vertex {
                pos: p.to_array(),
                normal: n.normalize_or_zero().to_array(),
                color: col,
                uv: [0.0, 0.0],
                kind,
            });
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2]);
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

    /// Append a Sculta prop model with a rigid+uniform-scale transform.
    /// Vertices flagged tintable (colour alpha < 0.5) take `tint`, or neutral grey without it.
    pub fn append_prop(&mut self, src: &props::PropModel, model: &Mat4, tint: Option<[f32; 4]>) {
        let base = self.verts.len() as u32;
        for v in &src.verts {
            let p = model.transform_point3(Vec3::from_array(v.pos));
            let n = model.transform_vector3(Vec3::from_array(v.normal)).normalize_or_zero();
            let mut color = v.color;
            if color[3] < 0.5 {
                color = match tint {
                    Some(c) => [c[0], c[1], c[2], 1.0],
                    None => [0.48, 0.48, 0.5, 1.0],
                };
            } else {
                color[3] = 1.0;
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

fn mix4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0]
}


fn smooth01(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sat3(c: [f32; 3]) -> f32 {
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    if mx <= 1e-5 { 0.0 } else { (mx - mn) / mx }
}

fn rgba3(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

/// Emits a smooth-shaded grid of vertices (row-major, rows x cols) with
/// neighbour-averaged normals. Winding does not matter (culling is off);
/// normals are flipped upward when they point below the horizon.
fn emit_grid(m: &mut Mesh, pos: &[Vec3], col: &[[f32; 4]], rows: usize, cols: usize, kind: f32) {
    let base = m.verts.len() as u32;
    for r in 0..rows {
        for c in 0..cols {
            let r0 = r.saturating_sub(1);
            let r1 = (r + 1).min(rows - 1);
            let c0 = c.saturating_sub(1);
            let c1 = (c + 1).min(cols - 1);
            let du = pos[r * cols + c1] - pos[r * cols + c0];
            let dv = pos[r1 * cols + c] - pos[r0 * cols + c];
            let mut n = du.cross(dv);
            if n.length_squared() < 1e-10 {
                n = Vec3::Y;
            }
            n = n.normalize();
            if n.y < 0.0 {
                n = -n;
            }
            let i = r * cols + c;
            m.verts.push(Vertex {
                pos: pos[i].to_array(),
                normal: n.to_array(),
                color: col[i],
                uv: [0.0, 0.0],
                kind,
            });
        }
    }
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            let a = base + (r * cols + c) as u32;
            let b = a + 1;
            let d = base + ((r + 1) * cols + c) as u32;
            let cc = d + 1;
            m.idx.extend_from_slice(&[a, b, cc, a, cc, d]);
        }
    }
}

/// Tapered tube between two points with smooth normals (trunks, branches, stems).
fn tube(m: &mut Mesh, a: Vec3, b: Vec3, r0: f32, r1: f32, c0: [f32; 4], c1: [f32; 4], sides: usize, kind: f32, bulge: f32) {
    let axis = b - a;
    if axis.length_squared() < 1e-8 {
        return;
    }
    let dir = axis.normalize();
    let helper = if dir.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
    let u = dir.cross(helper).normalize();
    let v = dir.cross(u).normalize();
    let rows = 3usize;
    let cols = sides + 1;
    let mut pos = Vec::with_capacity(rows * cols);
    let mut col = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        let t = r as f32 / (rows - 1) as f32;
        let center = a.lerp(b, t);
        let rad = (r0 + (r1 - r0) * t) * (1.0 + bulge * (1.0 - (2.0 * t - 1.0).powi(2)));
        let cc = [c0[0] + (c1[0] - c0[0]) * t, c0[1] + (c1[1] - c0[1]) * t, c0[2] + (c1[2] - c0[2]) * t, 1.0];
        for c in 0..cols {
            let ang = c as f32 / sides as f32 * TAU_2;
            let (sa, ca) = ang.sin_cos();
            pos.push(center + (u * ca + v * sa) * rad);
            col.push(cc);
        }
    }
    emit_grid(m, &pos, &col, rows, cols, kind);
}

/// Smooth organic blob (ellipsoid) with noise displacement; used for canopies and bushes.
fn blob(m: &mut Mesh, center: Vec3, rx: f32, ry: f32, rz: f32, seed: u32, col_lo: [f32; 4], col_hi: [f32; 4], kind: f32, rough: f32) {
    let rings = 5usize;
    let cols = 8usize;
    let mut pos = Vec::with_capacity(rings * (cols + 1));
    let mut col = Vec::with_capacity(rings * (cols + 1));
    for r in 0..rings {
        let t = r as f32 / (rings - 1) as f32;
        let lat = (t - 0.5) * std::f32::consts::PI;
        let (sl, cl) = lat.sin_cos();
        let cy = cl;
        for c in 0..=cols {
            let a = c as f32 / cols as f32 * TAU_2 + seed as f32 * 0.7 + r as f32 * 0.25;
            let (sa, ca) = a.sin_cos();
            let n = hash(seed.wrapping_mul(31) ^ (r as u32 * 17 + c as u32 * 7));
            let bump = 1.0 + (n - 0.5) * rough;
            let p = center + Vec3::new(ca * sl * rx * bump, cy * ry * bump, sa * sl * rz * bump);
            pos.push(p);
            let k = (cy * 0.5 + 0.5).clamp(0.0, 1.0) * 0.78 + n * 0.22;
            let k2 = k.clamp(0.0, 1.0);
            col.push([
                col_lo[0] + (col_hi[0] - col_lo[0]) * k2,
                col_lo[1] + (col_hi[1] - col_lo[1]) * k2,
                col_lo[2] + (col_hi[2] - col_lo[2]) * k2,
                1.0,
            ]);
        }
    }
    emit_grid(m, &pos, &col, rings, cols + 1, kind);
}

// Terrain rolling relief amplitude per look (0 = flat shelf).
fn shelf_roll_amp(look: Look) -> f32 {
    match look {
        Look::Hills => 2.9,
        Look::Forest => 1.9,
        Look::Desert => 0.75,
        _ => 0.0,
    }
}

fn lap_freq(f: f32, len: f32) -> f32 {
    (f * len / TAU_2).round().max(1.0) * TAU_2 / len
}

fn roll_noise(s: f32, x: f32, len: f32) -> f32 {
    let (f1, f2, f3, f4) = (
        lap_freq(0.034, len),
        lap_freq(0.071, len),
        lap_freq(0.123, len),
        lap_freq(0.019, len),
    );
    let v = 0.5
        + 0.30 * (s * f1 + 0.6).sin()
        + 0.22 * (s * f2 + x * 0.09 + 1.3).sin()
        + 0.16 * (s * f3 - x * 0.16 + 0.4).sin()
        + 0.08 * (s * f4 + x * 0.05 + 2.2).sin();
    v.clamp(0.0, 1.15)
}

fn terrain_roll(look: Look, extra: f32, s: f32, len: f32) -> f32 {
    let amp = shelf_roll_amp(look);
    if amp <= 0.0 {
        return 0.0;
    }
    let fade = smooth01(2.0, 13.0, extra) * (1.0 - smooth01(86.0, 98.0, extra) * 0.5);
    amp * fade * roll_noise(s, extra, len) - amp * 0.12 * smooth01(2.0, 13.0, extra)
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
    let ang = hash(seed) * TAU_2;
    let bend_dir = Vec3::new(ang.cos(), 0.0, ang.sin());
    let bend = 0.45 + hash(seed + 5) * 1.15;
    let trunk = c3(mix3(th.rock, th.ground, 0.35), 1.15);
    let trunk_hi = c3(mix3(th.rock, th.ground_hi, 0.45), 1.25);
    let leaf_dark = c3(mix3(th.prop, [0.02, 0.05, 0.02], 0.25), 0.95);
    let leaf = c3(mix3(th.prop, th.prop_hi, 0.45), 1.0);
    let leaf_hi = c3(mix3(th.prop, th.prop_hi, 0.75), 1.08);
    let segs = 6;
    let sides = 6;
    let mut prev_center = base;
    let mut prev_r = 0.27;
    for seg in 0..segs {
        let t0 = seg as f32 / segs as f32;
        let t1 = (seg + 1) as f32 / segs as f32;
        let c1 = base + Vec3::Y * (height * t1) + bend_dir * (bend * t1 * t1) * 0.55;
        let r1 = 0.27 - 0.13 * t1;
        let col = if seg % 2 == 0 { trunk } else { trunk_hi };
        tube(mesh, prev_center, c1, prev_r, r1, col, col, sides, 0.0, 0.04);
        prev_center = c1;
        prev_r = r1;
    }
    let top = prev_center;
    let fronds = 13;
    for i in 0..fronds {
        let a = i as f32 / fronds as f32 * TAU_2 + hash(seed + i as u32) * 0.42;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = 2.15 + hash(seed * 3 + i as u32) * 1.0;
        let droop = 1.05 + hash(seed + 7 + i as u32) * 0.65;
        let p1 = top + dir * (len * 0.40) + Vec3::Y * (0.56 + hash(seed + i as u32) * 0.12);
        let p2 = top + dir * (len * 0.78) - Vec3::Y * (droop * 0.25);
        let p3 = top + dir * len - Vec3::Y * droop;
        let wscale = 0.86 + hash(seed + 13 + i as u32) * 0.34;
        let w0 = side * (0.34 * wscale);
        let w1 = side * (0.27 * wscale);
        let w2 = side * (0.11 * wscale);
        let col = if i % 3 == 0 { leaf_hi } else if i % 3 == 1 { leaf } else { leaf_dark };
        let col_edge = mix4(mix4(col, c3(th.prop, 1.0), 0.45), [0.0, 0.0, 0.0, 1.0], 0.08);
        let n0 = Vec3::new(dir.x * 0.30, 0.92, dir.z * 0.30);
        let n1 = Vec3::new(dir.x * 0.45, 0.80, dir.z * 0.45);
        // spine + drooping blade in two segments, folded along the midrib
        mesh.tri_n(top, p1 + w0, p1, n0, n1, n0, col, col_edge, col, FOLIAGE_KIND);
        mesh.tri_n(top, p1, p1 - w0, n0, n0, n1, col, col, col_edge, FOLIAGE_KIND);
        mesh.quad_n(
            [p1 + w0, p2 + w1, p2, p1],
            [n1, n1, n1, n1],
            [col_edge, col_edge, col, col],
            FOLIAGE_KIND,
        );
        mesh.quad_n(
            [p1, p2, p2 - w1, p1 - w0],
            [n1, n1, n1, n1],
            [col, col, col_edge, col_edge],
            FOLIAGE_KIND,
        );
        mesh.tri_n(p2 + w1, p3, p2, n1, n1, n1, col_edge, col, col, FOLIAGE_KIND);
        mesh.tri_n(p2 - w1, p2, p3, n1, n1, n1, col_edge, col, col, FOLIAGE_KIND);
        let _ = w2;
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
    let sides = 22usize;
    let rings = 7usize;
    let cols = sides + 1;
    let peak_off = Vec3::new((hash(seed) - 0.5) * radius * 0.55, 0.0, (hash(seed + 1) - 0.5) * radius * 0.55);
    let low = c3(mix3(th.rock, th.ground, 0.12), 0.74);
    let mid = c3(th.rock, 1.02);
    let hi = c3(th.rock_hi, 1.08);
    let top_rock = c3(mix3(th.rock_hi, [0.72, 0.75, 0.82], 0.22), 1.02);
    let snow_col = [0.86, 0.90, 0.97, 1.0];
    let twist = seed as f32 * 0.37;
    let mut pos = Vec::with_capacity((rings + 1) * cols);
    let mut col = Vec::with_capacity((rings + 1) * cols);
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let y = height * t.powf(0.94);
        let center = base + peak_off * (t * t * 0.9) + Vec3::Y * y;
        let rad = if r == rings { 0.0 } else { radius * (1.0 - t).powf(0.84) };
        for c in 0..cols {
            let a = c as f32 / sides as f32 * TAU_2 + twist;
            let jitter = hash(seed.wrapping_mul(131) ^ (r as u32 * 31 + (c % sides) as u32 * 7));
            let ridge = 0.80 + 0.20 * (a * 3.0 + seed as f32 * 1.3).sin() + 0.09 * (a * 7.0 + seed as f32 * 0.7).sin();
            let rr = rad * ridge * (0.88 + 0.24 * jitter);
            pos.push(center + Vec3::new(a.cos() * rr, 0.0, a.sin() * rr));
            let basec = if t < 0.5 {
                let k = t / 0.5;
                [low[0] + (mid[0] - low[0]) * k, low[1] + (mid[1] - low[1]) * k, low[2] + (mid[2] - low[2]) * k, 1.0]
            } else {
                let k = ((t - 0.5) / 0.5).clamp(0.0, 1.0);
                [mid[0] + (hi[0] - mid[0]) * k, mid[1] + (hi[1] - mid[1]) * k, mid[2] + (hi[2] - mid[2]) * k, 1.0]
            };
            let mut c_final = if t > 0.78 {
                let k = ((t - 0.78) / 0.22).clamp(0.0, 1.0) * 0.75;
                [basec[0] + (top_rock[0] - basec[0]) * k, basec[1] + (top_rock[1] - basec[1]) * k, basec[2] + (top_rock[2] - basec[2]) * k, 1.0]
            } else { basec };
            if snow && r > 0 {
                let line = 0.56 + 0.09 * (a * 2.0 + seed as f32).sin() + 0.05 * (jitter - 0.5);
                let sm = smooth01(line, line + 0.13, t);
                if sm > 0.0 {
                    let k = sm * (0.82 + 0.18 * jitter);
                    c_final = [c_final[0] + (snow_col[0] - c_final[0]) * k, c_final[1] + (snow_col[1] - c_final[1]) * k, c_final[2] + (snow_col[2] - c_final[2]) * k, 1.0];
                }
            }
            col.push(c_final);
        }
    }
    emit_grid(mesh, &pos, &col, rings + 1, cols, ROCK_KIND);
}

/// Smooth eroded rock cliff / sea stack (kind ROCK_KIND).
fn cliff(mesh: &mut Mesh, base: Vec3, radius: f32, height: f32, seed: u32, th: &Theme, snow: bool) {
    let sides = 16usize;
    let cols = sides + 1;
    let profile: [(f32, f32); 6] = [(0.0, 1.04), (0.20, 0.98), (0.46, 0.84), (0.70, 0.63), (0.88, 0.38), (1.0, 0.0)];
    let low = c3(mix3(th.rock, th.ground, 0.18), 0.76);
    let mid = c3(th.rock, 1.0);
    let topc = if snow { [0.86, 0.90, 0.97, 1.0] } else { c3(th.rock_hi, 1.02) };
    let peak_off = Vec3::new((hash(seed) - 0.5) * radius * 0.55, 0.0, (hash(seed + 3) - 0.5) * radius * 0.55);
    let mut pos = Vec::with_capacity(profile.len() * cols);
    let mut col = Vec::with_capacity(profile.len() * cols);
    for (ri, &(t, rf)) in profile.iter().enumerate() {
        let y = -1.0 + (height + 1.0) * t;
        let center = base + peak_off * (t * t) + Vec3::Y * y;
        for c in 0..cols {
            let a = c as f32 / sides as f32 * TAU_2 + seed as f32 * 0.7;
            let jitter = hash(seed.wrapping_mul(97) ^ (ri as u32 * 29 + (c % sides) as u32 * 11));
            let lobe = 0.86 + 0.16 * (a * 3.0 + seed as f32 * 0.9).sin() + 0.08 * (a * 6.0 + seed as f32 * 0.3).sin();
            let rr = radius * rf * lobe * (0.88 + 0.24 * jitter);
            pos.push(center + Vec3::new(a.cos() * rr, 0.0, a.sin() * rr));
            let basec = if t < 0.5 {
                let k = t / 0.5;
                [low[0] + (mid[0] - low[0]) * k, low[1] + (mid[1] - low[1]) * k, low[2] + (mid[2] - low[2]) * k, 1.0]
            } else {
                let k = ((t - 0.5) / 0.5).clamp(0.0, 1.0);
                [mid[0] + (topc[0] - mid[0]) * k, mid[1] + (topc[1] - mid[1]) * k, mid[2] + (topc[2] - mid[2]) * k, 1.0]
            };
            if snow && t > 0.55 {
                let sm = smooth01(0.55, 0.78, t + 0.06 * (jitter - 0.5));
                col.push([basec[0] + (topc[0] - basec[0]) * sm, basec[1] + (topc[1] - basec[1]) * sm, basec[2] + (topc[2] - basec[2]) * sm, 1.0]);
            } else {
                col.push(basec);
            }
        }
    }
    emit_grid(mesh, &pos, &col, profile.len(), cols, ROCK_KIND);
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

/// Places a Sculta model if the prop library is loaded. Returns false to request the procedural fallback.
fn gantry_prop(m: &mut Mesh, f: &virazh_sim::Frame) -> bool {
    let model = frame_mat(f);
    props::with_model("gantry", |p| m.append_prop(p, &model, None)).is_some()
}

/// Matrix placing a prop at `center` with its local +Z facing `face` (horizontal).
fn face_mat(center: Vec3, face: Vec3, scale: f32) -> Mat4 {
    let z = face.normalize_or_zero();
    let x = Vec3::Y.cross(z);
    Mat4::from_cols(x.extend(0.0), Vec3::Y.extend(0.0), z.extend(0.0), center.extend(1.0)) * Mat4::from_scale(Vec3::splat(scale))
}

/// Sculta prefab (tower / warehouse / cabin) scaled to target height `h`.
fn building_prop(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, h: f32, col: [f32; 4], look: Look) -> bool {
    let r = hright(f);
    let c = Vec3::new(f.pos.x, 0.0, f.pos.z) + r * d + Vec3::Y * base_y;
    let to_road = -r * d.signum();
    let tint = Some([col[0], col[1], col[2], 1.0]);
    let (name, front_plus_z, scale) = match look {
        Look::Harbor | Look::Storm => ("warehouse", true, (h / 11.2).clamp(0.55, 1.35)),
        Look::Hills | Look::Forest => ("cabin", false, (h / 6.0).clamp(0.62, 1.15)),
        _ => ("tower", false, (h / 61.0).clamp(0.34, 1.25)),
    };
    let face = if front_plus_z { to_road } else { -to_road };
    let mat = face_mat(c, face, scale);
    props::with_model(name, |p| m.append_prop(p, &mat, tint)).is_some()
}

fn turbine_prop(m: &mut Mesh, base: Vec3, hub_h: f32, spin: f32) -> bool {
    let mat = Mat4::from_translation(base) * Mat4::from_rotation_y(spin) * Mat4::from_scale(Vec3::splat(hub_h / 30.1));
    props::with_model("turbine", |p| m.append_prop(p, &mat, None)).is_some()
}

fn lighthouse_prop(m: &mut Mesh, base: Vec3, target_h: f32) -> bool {
    let mat = Mat4::from_translation(base) * Mat4::from_scale(Vec3::splat(target_h / 21.3));
    props::with_model("lighthouse", |p| m.append_prop(p, &mat, None)).is_some()
}

fn crane_prop(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32) -> bool {
    let mat = frame_mat(f)
        * Mat4::from_translation(Vec3::new(d, base_y, 0.0))
        * Mat4::from_rotation_y(std::f32::consts::PI);
    props::with_model("crane", |p| m.append_prop(p, &mat, None)).is_some()
}

fn pine(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme, snow: bool) {
    let bark = rgba(0.17, 0.11, 0.075, 1.0);
    let bark_hi = rgba(0.25, 0.17, 0.11, 1.0);
    let trunk_h = h * 0.46;
    tube(m, base, base + Vec3::Y * trunk_h, h * 0.028 + 0.06, h * 0.014 + 0.02, bark, bark_hi, 7, 0.0, 0.05);
    let col_rim = c3(mix3(th.prop, th.prop_hi, 0.22), 1.0);
    let col_apex = c3(mix3(th.prop, th.prop_hi, 0.72), 1.06);
    let snow_rim = rgba(0.82, 0.88, 0.96, 1.0);
    let snow_apex = rgba(0.94, 0.96, 1.0, 1.0);
    let tiers = 6usize;
    for k in 0..tiers {
        let t = k as f32 / (tiers - 1) as f32;
        let y0 = base.y + h * (0.17 + t * 0.60);
        let tier_h = h * (0.31 - 0.12 * t);
        let r = h * (0.285 - 0.19 * t) * (0.9 + hash(seed + k as u32) * 0.2);
        if r < 0.05 {
            continue;
        }
        let c_rim = if k % 2 == 0 { col_rim } else { mix4(col_rim, col_apex, 0.25) };
        let apex = Vec3::new(base.x, y0 + tier_h, base.z);
        let sides = 11usize;
        let rot = hash(seed + k as u32 * 3) * 0.6;
        for i in 0..sides {
            let a0 = i as f32 / sides as f32 * TAU_2 + rot;
            let a1 = (i + 1) as f32 / sides as f32 * TAU_2 + rot;
            let j0 = 0.88 + 0.24 * hash(seed + k as u32 * 17 + i as u32);
            let j1 = 0.88 + 0.24 * hash(seed + k as u32 * 17 + (i + 1) as u32);
            let p0 = Vec3::new(base.x + a0.cos() * r * j0, y0, base.z + a0.sin() * r * j0);
            let p1 = Vec3::new(base.x + a1.cos() * r * j1, y0, base.z + a1.sin() * r * j1);
            let n0 = Vec3::new(a0.cos() * tier_h, r, a0.sin() * tier_h).normalize();
            let n1 = Vec3::new(a1.cos() * tier_h, r, a1.sin() * tier_h).normalize();
            let na = (n0 + n1 + Vec3::Y).normalize();
            // darken the underside rim slightly, light the tips
            let rim_c = [c_rim[0] * 0.86, c_rim[1] * 0.88, c_rim[2] * 0.86, 1.0];
            m.tri_n(p0, p1, apex, n0, n1, na, rim_c, rim_c, col_apex, FOLIAGE_KIND);
        }
        if snow {
            let sr = r * 0.52;
            let sy = y0 + tier_h * 0.48;
            let sheight = tier_h * 0.52;
            for i in 0..sides {
                let a0 = i as f32 / sides as f32 * TAU_2 + rot;
                let a1 = (i + 1) as f32 / sides as f32 * TAU_2 + rot;
                let p0 = Vec3::new(base.x + a0.cos() * sr, sy, base.z + a0.sin() * sr);
                let p1 = Vec3::new(base.x + a1.cos() * sr, sy, base.z + a1.sin() * sr);
                let n0 = Vec3::new(a0.cos() * sheight, sr, a0.sin() * sheight).normalize();
                let n1 = Vec3::new(a1.cos() * sheight, sr, a1.sin() * sheight).normalize();
                let na = (n0 + n1 + Vec3::Y).normalize();
                m.tri_n(p0, p1, Vec3::new(base.x, sy + sheight, base.z), n0, n1, na, snow_rim, snow_rim, snow_apex, FOLIAGE_KIND);
            }
        }
    }
}

fn tree(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme) {
    let bark = c3(mix3(th.rock, [0.20, 0.13, 0.08], 0.55), 0.95);
    let bark_hi = c3(mix3(th.ground, [0.24, 0.17, 0.10], 0.5), 1.0);
    let trunk_top = base + Vec3::Y * (h * 0.50);
    tube(m, base, trunk_top, h * 0.040 + 0.06, h * 0.020 + 0.02, bark, bark_hi, 7, 0.0, 0.06);
    let col_lo = c3(mix3(th.prop, [0.015, 0.04, 0.015], 0.18), 0.95);
    let col_mid = c3(mix3(th.prop, th.prop_hi, 0.45), 1.0);
    let col_hi = c3(mix3(th.prop, th.prop_hi, 0.82), 1.08);
    let r = h * (0.275 + hash(seed) * 0.05);
    // central crown plus overlapping satellite lobes for a full, irregular silhouette
    blob(m, base + Vec3::new(0.0, h * 0.63, 0.0), r, r * 0.84, r * 0.94, seed + 1, col_lo, col_hi, FOLIAGE_KIND, 0.22);
    let lobes = 6u32;
    for k in 0..lobes {
        let a = k as f32 / lobes as f32 * TAU_2 + hash(seed + k * 7) * 0.8;
        let rr = r * (0.54 + hash(seed + k * 11 + 3) * 0.20);
        let dist = r * (0.50 + hash(seed + k * 13 + 5) * 0.24);
        let cy = h * (0.47 + hash(seed + k * 17 + 9) * 0.31);
        let center = base + Vec3::new(a.cos() * dist, cy, a.sin() * dist);
        let cl = if k % 2 == 0 { col_mid } else { col_lo };
        let ch = if k % 2 == 0 { col_hi } else { col_mid };
        blob(m, center, rr, rr * 0.82, rr * 0.9, seed + k * 5 + 7, cl, ch, FOLIAGE_KIND, 0.24);
    }
}

fn bush(m: &mut Mesh, base: Vec3, s: f32, seed: u32, th: &Theme) {
    let col = c3(mix3(th.prop, th.prop_hi, 0.35), 1.0);
    let hi = c3(mix3(th.prop, th.prop_hi, 0.82), 1.06);
    let c0 = base + Vec3::Y * (s * 0.50);
    blob(m, c0, s * 0.72, s * 0.56, s * 0.68, seed + 1, col, hi, FOLIAGE_KIND, 0.26);
    blob(m, base + Vec3::new(s * 0.56, s * 0.36, s * 0.24), s * 0.50, s * 0.42, s * 0.48, seed + 7, col, hi, FOLIAGE_KIND, 0.28);
    blob(m, base + Vec3::new(-s * 0.48, s * 0.32, -s * 0.22), s * 0.46, s * 0.38, s * 0.44, seed + 13, col, hi, FOLIAGE_KIND, 0.28);
}

fn cactus(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme) {
    let col = c3(mix3(th.prop, th.prop_hi, 0.32), 1.0);
    let hi = c3(mix3(th.prop, th.prop_hi, 0.78), 1.05);
    let stem_r = (h * 0.075).max(0.22);
    let top = base + Vec3::Y * (h * 0.86);
    tube(m, base, top, stem_r, stem_r * 0.86, col, hi, 9, FOLIAGE_KIND, 0.05);
    blob(m, top, stem_r * 0.88, stem_r * 0.95, stem_r * 0.88, seed + 3, col, hi, FOLIAGE_KIND, 0.10);
    if hash(seed) > 0.2 {
        let s = if hash(seed + 5) > 0.5 { 1.0 } else { -1.0 };
        let ay = base + Vec3::Y * (h * 0.38);
        let elbow = ay + Vec3::new(s * stem_r * 2.7, 0.0, 0.0);
        tube(m, ay + Vec3::Y * (-stem_r * 0.2), elbow, stem_r * 0.62, stem_r * 0.56, col, col, 8, FOLIAGE_KIND, 0.08);
        let arm_top = elbow + Vec3::Y * (h * 0.34);
        tube(m, elbow, arm_top, stem_r * 0.58, stem_r * 0.52, col, hi, 8, FOLIAGE_KIND, 0.06);
        blob(m, arm_top, stem_r * 0.54, stem_r * 0.58, stem_r * 0.54, seed + 9, col, hi, FOLIAGE_KIND, 0.10);
    }
    if hash(seed + 11) > 0.42 {
        let s = if hash(seed + 5) > 0.5 { -1.0 } else { 1.0 };
        let ay = base + Vec3::Y * (h * 0.50);
        let elbow = ay + Vec3::new(s * stem_r * 2.3, 0.0, 0.0);
        tube(m, ay, elbow, stem_r * 0.56, stem_r * 0.50, col, col, 8, FOLIAGE_KIND, 0.08);
        let arm_top = elbow + Vec3::Y * (h * 0.24);
        tube(m, elbow, arm_top, stem_r * 0.52, stem_r * 0.46, col, hi, 8, FOLIAGE_KIND, 0.06);
        blob(m, arm_top, stem_r * 0.48, stem_r * 0.52, stem_r * 0.48, seed + 17, col, hi, FOLIAGE_KIND, 0.10);
    }
}

fn mesa(m: &mut Mesh, base: Vec3, r: f32, h: f32, seed: u32, th: &Theme, snow: bool) {
    let low = c3(mix3(th.rock, th.ground, 0.30), 0.90);
    let mid = c3(mix3(th.rock, th.rock_hi, 0.45), 1.0);
    let upper = c3(mix3(th.rock, th.rock_hi, 0.75), 1.04);
    let top = if snow { [0.86, 0.90, 0.97, 1.0] } else { c3(mix3(th.rock_hi, th.ground_hi, 0.35), 1.02) };
    let sides = 18usize;
    let cols = sides + 1;
    let layers: [(f32, f32); 5] = [(0.0, 1.04), (0.24, 0.96), (0.56, 0.88), (0.86, 0.80), (1.0, 0.72)];
    let mut pos = Vec::with_capacity(layers.len() * cols);
    let mut col = Vec::with_capacity(layers.len() * cols);
    for (ri, &(t, rf)) in layers.iter().enumerate() {
        for c in 0..cols {
            let a = c as f32 / sides as f32 * TAU_2 + seed as f32 * 0.5;
            let j = hash(seed.wrapping_mul(73) ^ (ri as u32 * 19 + (c % sides) as u32 * 13));
            let lobe = 0.92 + 0.10 * (a * 3.0 + seed as f32 * 0.6).sin() + 0.06 * (a * 5.0 + seed as f32) .cos();
            let rr = r * rf * lobe * (0.94 + 0.12 * j);
            let y = -1.0 + (h + 1.0) * t;
            pos.push(base + Vec3::new(a.cos() * rr, y, a.sin() * rr));
            let k = t.clamp(0.0, 1.0);
            let basec = if k < 0.5 {
                let u = k / 0.5;
                [low[0] + (mid[0] - low[0]) * u, low[1] + (mid[1] - low[1]) * u, low[2] + (mid[2] - low[2]) * u, 1.0]
            } else {
                let u = (k - 0.5) / 0.5;
                [mid[0] + (upper[0] - mid[0]) * u, mid[1] + (upper[1] - mid[1]) * u, mid[2] + (upper[2] - mid[2]) * u, 1.0]
            };
            col.push(basec);
        }
    }
    emit_grid(m, &pos, &col, layers.len(), cols, ROCK_KIND);
    // flat summit cap
    let top_ring = &pos[(layers.len() - 1) * cols..];
    let cap_c = if snow { top } else { mix4(top, upper, 0.35) };
    let center = base + Vec3::Y * h;
    for c in 0..sides {
        let a = top_ring[c];
        let b = top_ring[c + 1];
        let na = (a - center).normalize_or_zero();
        let nb = (b - center).normalize_or_zero();
        m.tri_n(center, a, b, Vec3::Y, (na + Vec3::Y).normalize(), (nb + Vec3::Y).normalize(), cap_c, cap_c, cap_c, ROCK_KIND);
    }
}

/// Smooth grass-covered rolling hill (kind TERRAIN_KIND).
fn grass_hill(m: &mut Mesh, base: Vec3, radius: f32, height: f32, seed: u32, th: &Theme) {
    let sides = 20usize;
    let rings = 6usize;
    let cols = sides + 1;
    let low = c3(mix3(th.ground, th.ground_hi, 0.25), 1.0);
    let mid = c3(mix3(th.ground, th.ground_hi, 0.62), 1.0);
    let high = c3(mix3(th.ground_hi, [0.32, 0.36, 0.14], 0.22), 1.04);
    let sx = 0.9 + hash(seed * 7 + 1) * 0.35;
    let sz = 0.95 + hash(seed * 11 + 3) * 0.45;
    let mut pos = Vec::with_capacity((rings + 1) * cols);
    let mut col = Vec::with_capacity((rings + 1) * cols);
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        for c in 0..cols {
            let a = c as f32 / sides as f32 * TAU_2 + seed as f32 * 0.4;
            let jitter = hash(seed.wrapping_mul(53) ^ (r as u32 * 23 + (c % sides) as u32 * 9));
            let lobe = 0.90 + 0.10 * (a * 2.0 + seed as f32).sin() + 0.06 * (a * 5.0 + seed as f32 * 0.7).cos();
            let rr = radius * t * lobe * (0.93 + 0.14 * jitter) * if r == rings { 1.0 } else { 1.0 };
            let dome = (1.0 - t * t).clamp(0.0, 1.0).powf(0.82);
            let bump = 1.0 + 0.10 * (a * 3.0 + seed as f32).sin() * t;
            let y = height * dome * bump - 0.15 * t;
            pos.push(base + Vec3::new(a.cos() * rr * sx, y, a.sin() * rr * sz));
            let k = (dome * 0.75 + 0.25 * (0.5 + 0.5 * (a * 4.0 + seed as f32).sin()) * t).clamp(0.0, 1.0);
            let c_final = if k < 0.55 {
                let u = k / 0.55;
                [low[0] + (mid[0] - low[0]) * u, low[1] + (mid[1] - low[1]) * u, low[2] + (mid[2] - low[2]) * u, 1.0]
            } else {
                let u = (k - 0.55) / 0.45;
                [mid[0] + (high[0] - mid[0]) * u, mid[1] + (high[1] - mid[1]) * u, mid[2] + (high[2] - mid[2]) * u, 1.0]
            };
            col.push(c_final);
        }
    }
    emit_grid(m, &pos, &col, rings + 1, cols, TERRAIN_KIND);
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

fn shelf_shape(city: bool) -> &'static [(f32, f32)] {
    if city {
        &[(0.0, 0.0), (1.8, -0.05), (2.6, 0.20), (10.2, 0.20), (11.4, 0.32), (58.0, 0.32), (61.0, -6.0)]
    } else {
        &[(0.0, 0.0), (1.8, -0.04), (4.0, 0.06), (9.0, 0.30), (18.0, 0.78), (32.0, 1.45), (50.0, 2.05), (72.0, 2.35), (92.0, 1.9), (100.0, -6.0)]
    }
}

/// Terrain height (relative to the track frame) on a shelf side, `extra` metres from the road edge.
fn shelf_height(look: Look, extra: f32, s: f32, len: f32) -> f32 {
    let city = matches!(look, Look::Coast | Look::City | Look::Harbor);
    let shape = shelf_shape(city);
    let mut base = shape.last().unwrap().1;
    for w in shape.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        if extra >= x0 && extra <= x1 {
            let t = ((extra - x0) / (x1 - x0)).clamp(0.0, 1.0);
            base = y0 + (y1 - y0) * t;
            break;
        }
    }
    base + terrain_roll(look, extra, s, len)
}

fn shelf_profile(half: f32, th: &Theme, city: bool, look: Look) -> Vec<(f32, f32, [f32; 4])> {
    let g0 = c3(th.ground, 1.0);
    let g1 = c3(th.ground_hi, 1.0);
    let gm = c3(mix3(th.ground, th.ground_hi, 0.45), 1.0);
    let edge = c3(mix3(th.ground_hi, th.building[1], 0.35), 1.0);
    let mid = c3(mix3(th.ground, th.building[0], if city { 0.35 } else { 0.12 }), 1.0);
    let mid_d = c3(mix3(th.building[0], th.rock, 0.35), 0.95);
    let ground = c3(mix3(mix3(th.ground, th.rock, 0.3), th.building[0], if city { 0.35 } else { 0.08 }), 0.85);
    let deep = c3(th.rock, 0.45);
    let shape = shelf_shape(city);
    if city {
        let cols = [g0, g1, edge, mid, mid_d, ground, deep];
        shape.iter().enumerate().map(|(i, &(e, d))| (half + e, d, cols[i])).collect()
    } else {
        let _ = look;
        let cols = [g0, g1, merge(g1, gm, 0.35), gm, c3(mix3(th.ground, th.ground_hi, 0.30), 1.0), c3(mix3(th.ground, th.ground_hi, 0.62), 1.0), g1, c3(mix3(th.ground, th.ground_hi, 0.50), 1.0), gm, deep];
        shape.iter().enumerate().map(|(i, &(e, d))| (half + e, d, cols[i])).collect()
    }
}

fn merge(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0]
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
            (half + 2.2, -0.10, sand_mid),
            (half + 5.0, -0.38, sand),
            (half + 9.0, -0.78, sand_mid),
            (half + 14.0, -1.45, sand),
            (half + 19.0, -2.3, wet),
            (half + 28.0, -6.0, deep),
        ]
    } else {
        vec![
            (half, 0.0, sand),
            (half + 1.8, -0.12, sand_mid),
            (half + 3.4, -0.42, sand),
            (half + 6.0, -1.05, sand_mid),
            (half + 8.4, -1.65, sand),
            (half + 10.5, -2.7, wet),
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
    let len = track.length;
    let road_col = rgba(0.09, 0.085, 0.12, 1.0);

    // ---- sea plane (kind -2): covers the whole loop with a wide horizon margin
    {
        let y = -6.0;
        let (mut min_x, mut max_x, mut min_z, mut max_z) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for i in 0..64 {
            let p = track.center(i as f32 / 64.0 * len);
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_z = min_z.min(p.z);
            max_z = max_z.max(p.z);
        }
        let pad = 900.0;
        let a = Vec3::new(min_x - pad, y, min_z - pad);
        let b = Vec3::new(max_x + pad, y, min_z - pad);
        let c = Vec3::new(max_x + pad, y, max_z + pad);
        let d = Vec3::new(min_x - pad, y, max_z + pad);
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

    // ---- road ribbon (kind -1) with shader-painted markings; closed ring
    {
        let rows = (len / 2.0).round().max(8.0) as usize;
        let step = len / rows as f32;
        let cols = 6usize;
        let n_rows = rows + 1;
        let base = m.verts.len() as u32;
        for row in 0..n_rows {
            let s = row as f32 * step;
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

    // ---- embankments: rolling natural shelves on land sides, beach drops elsewhere
    let (left_shelf, right_shelf) = match look {
        Look::Coast | Look::Harbor => (true, false),
        Look::City => (true, true),
        Look::Snow | Look::Polar | Look::Coral | Look::Storm | Look::Crystal => (false, false),
        Look::Desert | Look::Hills | Look::Forest => (true, true),
    };
    {
        let rows = (len / 3.0).round().max(8.0) as usize;
        let step = len / rows as f32;
        let n_rows = rows + 1;
        let cityish = matches!(look, Look::Coast | Look::City | Look::Harbor);
        let shallow = look == Look::Coral;
        for side in [-1.0f32, 1.0] {
            let shelf = if side < 0.0 { left_shelf } else { right_shelf };
            let prof = if shelf { shelf_profile(half, th, cityish, look) } else { natural_profile(half, th, shallow) };
            let rw = prof.len();
            let mut pos = Vec::with_capacity(n_rows * rw);
            let mut col = Vec::with_capacity(n_rows * rw);
            for row in 0..n_rows {
                let s = row as f32 * step;
                let f = track.frame(s);
                for (off, drop, c) in &prof {
                    let extra = off - half;
                    let roll = if shelf { terrain_roll(look, extra, s, len) } else { 0.0 };
                    let p = f.pos + f.right * (side * off) + Vec3::Y * (drop + roll);
                    pos.push(p);
                    let tint = 0.94 + 0.12 * hash(row as u32 * 131 + (extra * 10.0) as u32 * 7 + if side < 0.0 { 1 } else { 2 });
                    col.push([c[0] * tint, c[1] * tint, c[2] * tint, 1.0]);
                }
            }
            emit_grid(&mut m, &pos, &col, n_rows, rw, TERRAIN_KIND);
        }
    }

    // ---- steel guardrails with posts and reflectors
    {
        let rail_col = rgba(0.27, 0.265, 0.25, 1.0);
        let post_col = rgba(0.105, 0.10, 0.095, 1.0);
        let refl = rgba(1.0, 0.80, 0.46, 1.0);
        let n = (len / 4.0).round().max(4.0) as usize;
        let step = len / n as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..n {
                let s0 = i as f32 * step;
                let s1 = (i + 1) as f32 * step;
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
                m.quad(t0, t1, u1, u0, inward, rail_col, 0.0, false);
                m.quad(u0, u1, u1 - th_v, u0 - th_v, Vec3::Y, rail_col, 0.0, false);
                m.quad(u1 - th_v, u0 - th_v, t0 - th_v, t1 - th_v, -inward, rail_col, 0.0, false);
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
        while s < track.length {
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
                    let pc = Vec3::new(base.x, -6.0 + h * 0.92, base.z);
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
        let step_nom = if look == Look::Harbor { 46.0 } else { 27.0 } * if look == Look::Coral { 0.82 } else { 1.0 };
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step + (hash(i * 7 + 1) - 0.5) * 8.0;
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
        let step2_nom = if look == Look::Harbor { 58.0 } else if look == Look::Coral { 31.0 } else { 37.0 };
        let count2 = (len / step2_nom).round().max(1.0) as u32;
        let step2 = len / count2 as f32;
        for i in 0..count2 {
            let s = i as f32 * step2 + (hash(i * 19 + 3) - 0.5) * 10.0;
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
        let step_nom = 15.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step + (hash(i * 7 + 2) - 0.5) * 6.0;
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
        let step_nom = 22.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            let shelf = if side < 0.0 { left_shelf } else { right_shelf };
            for i in 0..count {
                if hash(i * 29 + if side < 0.0 { 1 } else { 2 }) > pine_density * 0.86 + 0.1 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 7 + 3) - 0.5) * 12.0;
                let f = track.frame(s);
                let (off, y, h): (f32, f32, f32) = if shelf {
                    let extra = 6.0 + hash(i * 13 + 5 + (side > 0.0) as u32) * 28.0;
                    (half + extra, shelf_height(look, extra, s, len) - 0.06, 6.5 + hash(i * 3 + 2) * 5.5)
                } else {
                    let o = half + 4.6 + hash(i * 13 + 5) * 5.2;
                    (o, -0.32 - (o - half - 3.0) * 0.16, 5.4 + hash(i * 3 + 2) * 4.8)
                };
                let base = f.pos + f.right * (side * off) + Vec3::Y * y;
                pine(&mut m, base, h, i * 17 + 3 + if side > 0.0 { 101 } else { 0 }, th, snowy && look == Look::Polar);
                if hash(i * 37 + 9) > 0.62 {
                    let b2 = base + f.tangent * 2.2 + f.right * (side * 1.6) + Vec3::Y * (-0.12);
                    pine(&mut m, b2, h * 0.62, i * 41 + 7, th, snowy && look == Look::Polar);
                }
            }
        }
    }

    // ---- deciduous trees, bushes, cacti
    if matches!(look, Look::Hills | Look::Forest | Look::Storm) {
        let density = match look { Look::Hills => 0.8, Look::Forest => 0.45, _ => 0.3 };
        let step_nom = 25.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 4 } else { 8 }) > density {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 17 + 1) - 0.5) * 14.0;
                let f = track.frame(s);
                let shelf = if side < 0.0 { left_shelf } else { right_shelf };
                let extra = 5.5 + hash(i * 13 + 7) * 26.0;
                let off = if shelf { half + extra } else { half + 4.4 + hash(i * 13 + 7) * 5.0 };
                let y = if shelf { shelf_height(look, extra, s, len) - 0.08 } else { -0.32 - (off - half - 3.0) * 0.16 };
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
        let step_nom = 29.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 3 } else { 7 }) > 0.62 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 17 + 1) - 0.5) * 14.0;
                let f = track.frame(s);
                let extra = 6.0 + hash(i * 13 + 7) * 24.0;
                let off = half + extra;
                let base = f.pos + f.right * (side * off) + Vec3::Y * (shelf_height(look, extra, s, len) - 0.06);
                if hash(i * 3 + 2) > 0.3 {
                    cactus(&mut m, base, 2.6 + hash(i * 5 + 4) * 2.2, i * 19 + 3, th);
                } else {
                    bush(&mut m, base, 1.2 + hash(i * 7 + 2) * 0.9, i * 23 + 5, th);
                }
            }
        }
    }
    if look == Look::Hills {
        let step_nom = 33.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 41 + if side < 0.0 { 2 } else { 6 }) > 0.5 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 19 + 1) - 0.5) * 16.0;
                let f = track.frame(s);
                let extra = 12.0 + hash(i * 11 + 7) * 34.0;
                let off = half + extra;
                let base = f.pos + f.right * (side * off) + Vec3::Y * (shelf_height(look, extra, s, len) - 0.08);
                bush(&mut m, base, 1.8 + hash(i * 7 + 2) * 1.6, i * 23 + 5, th);
            }
        }
    }

    // ---- crystal formations (Crystal fields)
    if look == Look::Crystal {
        let step_nom = 17.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 5 } else { 9 }) > 0.72 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 17 + 1) - 0.5) * 9.0;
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
        let step_nom = match look { Look::Hills | Look::Forest => 58.0f32, _ => 44.0 };
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step;
            let f = track.frame(s);
            if left_shelf {
                let d = -(half + 2.5);
                let base = f.pos + f.right * d + Vec3::Y * (shelf_height(look, 2.5, s, len) + 0.02);
                lamp(&mut m, base, f.right, th);
            }
            if i % 2 == 1 {
                let s2 = s + step * 0.5;
                let f2 = track.frame(s2);
                let d2 = half + (if right_shelf { 2.5 } else { 1.5 });
                let y2 = if right_shelf { shelf_height(look, 2.5, s2, len) + 0.02 } else { -0.05 };
                let base2 = f2.pos + f2.right * d2 + Vec3::Y * y2;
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
            let (step_nom, base_off, spread, hmin, hmax, ware): (f32, f32, f32, f32, f32, bool) = match look {
                Look::Coast => (82.0, 25.0, 22.0, 13.0, 57.0, false),
                Look::City => (58.0, 17.0, 24.0, 16.0, 74.0, false),
                Look::Harbor => (78.0, 24.0, 14.0, 8.0, 15.0, true),
                Look::Hills => (150.0, 22.0, 24.0, 4.5, 8.0, false),
                Look::Forest => (190.0, 22.0, 26.0, 4.0, 7.0, false),
                _ => (150.0, 20.0, 24.0, 7.0, 13.0, true),
            };
            let count = (len / step_nom).round().max(1.0) as u32;
            let step = len / count as f32;
            for i in 0..count {
                let seed = i * 11 + idx * 97 + 5;
                let s = i as f32 * step + (hash(i * 11 + 3 + idx) - 0.5) * step * 0.3;
                let f = track.frame(s);
                let small = matches!(look, Look::Hills | Look::Forest);
                let w = if ware { 14.0 + hash(i * 5 + 1 + idx) * 8.0 } else if small { 6.5 + hash(i * 5 + 1 + idx) * 4.0 } else { 9.0 + hash(i * 5 + 1 + idx) * 11.0 };
                let dep = if ware { 9.0 + hash(i * 13 + 4 + idx) * 5.0 } else if small { 5.5 + hash(i * 13 + 4 + idx) * 3.0 } else { 9.0 + hash(i * 13 + 4 + idx) * 8.0 };
                let h = if look == Look::Coast || look == Look::City {
                    hmin + hash(i * 7 + 2 + idx).powf(1.6) * (hmax - hmin)
                } else {
                    hmin + hash(i * 7 + 2 + idx) * (hmax - hmin)
                };
                let extra = base_off + hash(i * 17 + 6 + idx) * spread;
                let d = side * (half + extra);
                let col = palette[((hash(i * 3 + 9 + idx) * 5.99) as usize) % 6];
                let base_y = if small {
                    f.pos.y + shelf_height(look, extra, s, len) - 0.25
                } else {
                    f.pos.y + 0.26
                };
                if !building_prop(&mut m, &f, d, base_y, h, col, look) {
                    building(&mut m, &f, d, base_y, w, dep, h, col, seed, th);
                }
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
                    let s2 = s + step * 0.35 + hash(i * 43 + 1 + idx) * step * 0.25;
                    let f2 = track.frame(s2);
                    let col2 = palette[((hash(i * 47 + 2 + idx) * 5.99) as usize) % 6];
                    if !building_prop(&mut m, &f2, d2, f2.pos.y + 0.26, h2, col2, look) {
                        building(&mut m, &f2, d2, f2.pos.y + 0.26, w2, dep2, h2, col2, seed + 5, th);
                    }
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
            let f = track.frame(s);
            if !crane_prop(&mut m, &f, -(half + 21.0), 0.4) {
                crane(&mut m, &f, -(half + 21.0), 0.4, 24.0 + hash(i * 3 + 1) * 8.0, th);
            }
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
            let top = Vec3::new(p.x, -6.0 + 15.0 * 0.92, p.z);
            if !lighthouse_prop(&mut m, top, 19.0) {
                lighthouse(&mut m, top, 19.0, th);
            }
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
            let extra = 54.0 + hash(i * 7 + 2) * 20.0;
            let d = side * (half + extra);
            let p = f.pos + f.right * d;
            let gy = f.pos.y + shelf_height(look, extra, s, len) - 0.15;
            let hub = 26.0 + hash(i * 5 + 4) * 8.0;
            let base = Vec3::new(p.x, gy, p.z);
            if !turbine_prop(&mut m, base, hub, hash(i * 3 + 1) * TAU_2) {
                turbine(&mut m, base, hub, hash(i * 3 + 1) * TAU_2, th);
            }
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
                let by = if look == Look::Hills {
                    f.pos.y + shelf_height(look, off - half, s, len) + 0.05
                } else {
                    f.pos.y + if side < 0.0 && look != Look::City { 0.26 } else { 0.2 }
                };
                billboard(&mut m, &f, side * off, by, 11.0, 4.4, 5.6, th);
            }
        }
    }

    // ---- distant landforms (outer side only so the infield stays open)
    if look == Look::Desert {
        let step_nom = 150.0;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step + (hash(i * 5 + 1) - 0.5) * step * 0.4;
            let f = track.frame(s);
            let d = 95.0 + hash(i * 5 + 9) * 110.0;
            let base = f.pos + f.right * d + Vec3::Y * (-6.0);
            let r = 32.0 + hash(i * 3 + 1) * 34.0;
            let h = 26.0 + hash(i * 11 + 4) * 46.0;
            mesa(&mut m, base, r, h, i * 7 + 3, th, false);
            if hash(i * 13 + 2) > 0.5 {
                mesa(&mut m, base + Vec3::new(18.0, 0.0, 12.0), r * 0.6, h * 0.7, i * 11 + 5, th, false);
            }
        }
    } else {
        let step_nom = if look == Look::City { 175.0 } else if look == Look::Hills { 115.0 } else { 130.0 };
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        let snow_caps = snowy;
        for i in 0..count {
            let s = i as f32 * step + (hash(i * 5 + 1) - 0.5) * step * 0.35;
            let f = track.frame(s);
            let d = 130.0 + hash(i * 5 + 9) * 130.0;
            let base = f.pos + f.right * d + Vec3::Y * (-6.0);
            let r = 55.0 + hash(i * 3 + 1) * 55.0;
            let h = (36.0 + hash(i * 11 + 4) * 50.0) * if look == Look::Hills { 0.6 } else { 1.0 };
            if look == Look::Hills {
                // rolling green hills behind the shelf instead of rocky peaks
                let off2 = 118.0 + hash(i * 7 + 2) * 68.0;
                let base2 = f.pos + f.right * off2 + Vec3::Y * (-2.0);
                grass_hill(&mut m, base2, 48.0 + hash(i * 13 + 5) * 30.0, 24.0 + hash(i * 17 + 8) * 26.0, i + 3, th);
            }
            mountain(&mut m, base, r, h, i, th, snow_caps && hash(i * 7 + 3) > 0.25);
        }
        if look == Look::City || look == Look::Crystal {
            // extra mid-distance silhouettes for skyline depth
            let step_mid = len / 8.0;
            for i in 0..8u32 {
                let s = i as f32 * step_mid + 70.0;
                let f = track.frame(s);
                let d = half + 86.0 + hash(i * 5 + 1) * 40.0;
                let base = f.pos + f.right * d + Vec3::Y * (-6.0);
                if look == Look::Crystal {
                    crystal(&mut m, base + Vec3::Y * 4.0, 12.0 + hash(i * 3 + 2) * 10.0, i * 9 + 2, th);
                } else {
                    mesa(&mut m, base, 26.0 + hash(i * 3 + 1) * 18.0, 30.0 + hash(i * 11 + 4) * 40.0, i * 5 + 3, th, false);
                }
            }
        }
    }

    // ---- start / finish arch: a closed lap starts and finishes at the same gate
    {
        let f = track.frame(0.0);
        if !gantry_prop(&mut m, &f) {
            arch(&mut m, &f, th);
        }
    }

    m
}
