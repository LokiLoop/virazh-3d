//! Procedural low-poly geometry. Everything is built on the CPU; the static
//! world becomes one vertex/index buffer, moving objects are merged each frame.

pub use virazh_assets::Vertex;
use virazh_assets::vprop as props;
use glam::{Mat4, Vec3};
use virazh_sim::theme::Theme;
use virazh_sim::track::ROAD_HALF;
use virazh_sim::Track;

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
/// Vertical offset of the painted road ribbon above the track frame (`f.pos`).
pub const ROAD_SURFACE_LIFT: f32 = 0.02;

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

    /// Push a single indexed vertex (uv 0,0) and return its index.
    #[inline]
    fn vtx(&mut self, p: Vec3, n: Vec3, c: [f32; 4], kind: f32) -> u32 {
        let i = self.verts.len() as u32;
        self.verts.push(Vertex {
            pos: p.to_array(),
            normal: n.normalize_or_zero().to_array(),
            color: c,
            uv: [0.0, 0.0],
            kind,
        });
        i
    }

    #[inline]
    fn tri_i(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    #[inline]
    fn quad_i(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.idx.extend_from_slice(&[a, b, c, a, c, d]);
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
    // deep gold with moderate emissive so bloom reads as a warm glint, not a white blob
    let gold = rgba(0.95, 0.62, 0.10, 1.0);
    let rim = rgba(0.80, 0.42, 0.05, 1.0);
    cyl_z(&mut m, 0.07, 0.55, gold, 0.40, 8);
    // inner face highlight
    cyl_z(&mut m, 0.075, 0.34, rim, 0.55, 8);
    m
}

/// Vertical cylinder (axis +Y) from `y0` to `y1`, used by the destructible roadwork props.
fn vcyl(m: &mut Mesh, cx: f32, cz: f32, r0: f32, r1: f32, y0: f32, y1: f32, color: [f32; 4], sides: usize) {
    for i in 0..sides {
        let a0 = i as f32 / sides as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let n = Vec3::new((c0 + c1) * 0.5, 0.0, (s0 + s1) * 0.5);
        m.quad(
            Vec3::new(cx + c0 * r0, y0, cz + s0 * r0),
            Vec3::new(cx + c1 * r0, y0, cz + s1 * r0),
            Vec3::new(cx + c1 * r1, y1, cz + s1 * r1),
            Vec3::new(cx + c0 * r1, y1, cz + s0 * r1),
            n,
            color,
            PROP_KIND,
            false,
        );
    }
}

/// Destructible obstacles on the shoulder: 0 = striped barrel, 1 = wooden crate, 2 = roadwork board.
pub fn obstacle_template(kind: u8) -> Mesh {
    let mut m = Mesh::new();
    match kind % 3 {
        0 => {
            let orange = rgba(1.0, 0.36, 0.05, 1.0);
            let white = rgba(0.94, 0.94, 0.90, 1.0);
            let dark = rgba(0.14, 0.13, 0.13, 1.0);
            for (y0, y1, col) in [
                (0.0, 0.22, dark),
                (0.22, 0.46, orange),
                (0.46, 0.64, white),
                (0.64, 0.88, orange),
                (0.88, 0.96, dark),
            ] {
                vcyl(&mut m, 0.0, 0.0, 0.42, 0.42, y0, y1, col, 10);
            }
            vcyl(&mut m, 0.0, 0.0, 0.33, 0.33, 0.96, 0.965, dark, 10);
        }
        1 => {
            let wood = rgba(0.62, 0.38, 0.16, 1.0);
            let edge = rgba(0.36, 0.21, 0.08, 1.0);
            let tape = rgba(1.0, 0.78, 0.08, 1.0);
            m.box_at(Vec3::new(0.0, 0.46, 0.0), Vec3::new(0.46, 0.46, 0.46), wood, PROP_KIND, false);
            m.box_at(Vec3::new(0.0, 0.92, 0.0), Vec3::new(0.5, 0.05, 0.5), edge, PROP_KIND, false);
            m.box_at(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.5, 0.05, 0.5), edge, PROP_KIND, false);
            m.box_at(Vec3::new(0.0, 0.46, 0.47), Vec3::new(0.1, 0.46, 0.02), tape, PROP_KIND, false);
            m.box_at(Vec3::new(0.47, 0.46, 0.0), Vec3::new(0.02, 0.46, 0.1), tape, PROP_KIND, false);
        }
        _ => {
            let orange = rgba(1.0, 0.38, 0.05, 1.0);
            let white = rgba(0.95, 0.95, 0.92, 1.0);
            let dark = rgba(0.10, 0.10, 0.12, 1.0);
            // A-frame board facing traffic (-Z) with orange/white diagonal blocks
            for (i, col) in [orange, white, orange, white, orange].iter().enumerate() {
                let x = -0.96 + i as f32 * 0.48;
                m.box_at(Vec3::new(x, 0.72, 0.0), Vec3::new(0.235, 0.26, 0.07), *col, PROP_KIND, false);
            }
            m.box_at(Vec3::new(0.0, 0.44, 0.0), Vec3::new(1.18, 0.045, 0.09), dark, PROP_KIND, false);
            for sx in [-0.95f32, 0.95] {
                m.box_at(Vec3::new(sx, 0.22, 0.0), Vec3::new(0.06, 0.24, 0.34), dark, PROP_KIND, false);
            }
            m.box_at(Vec3::new(0.0, 1.05, 0.0), Vec3::new(0.16, 0.08, 0.08), dark, PROP_KIND, false);
        }
    }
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
/// Indexed: two jittered latitude rings wrapped around shared poles (16 verts, 28 tris).
fn blob(m: &mut Mesh, center: Vec3, rx: f32, ry: f32, rz: f32, seed: u32, col_lo: [f32; 4], col_hi: [f32; 4], kind: f32, rough: f32) {
    let cols = 7usize;
    let col_k = |cy: f32, n: f32| -> [f32; 4] {
        let k = ((cy * 0.5 + 0.5).clamp(0.0, 1.0) * 0.78 + n * 0.22).clamp(0.0, 1.0);
        [
            col_lo[0] + (col_hi[0] - col_lo[0]) * k,
            col_lo[1] + (col_hi[1] - col_lo[1]) * k,
            col_lo[2] + (col_hi[2] - col_lo[2]) * k,
            1.0,
        ]
    };
    let n_sp = hash(seed.wrapping_mul(31));
    let sp = m.vtx(
        center + Vec3::new(0.0, -ry * (1.0 + (n_sp - 0.5) * rough), 0.0),
        Vec3::NEG_Y,
        col_k(-1.0, n_sp),
        kind,
    );
    let mut ring_start = [0u32; 2];
    for r in 0..2usize {
        let t = (r + 1) as f32 / 3.0;
        let lat = (t - 0.5) * std::f32::consts::PI;
        let (sl, cl) = lat.sin_cos();
        ring_start[r] = m.verts.len() as u32;
        for c in 0..cols {
            let a = c as f32 / cols as f32 * TAU_2 + seed as f32 * 0.7 + (r + 1) as f32 * 0.25;
            let (sa, ca) = a.sin_cos();
            let n = hash(seed.wrapping_mul(31) ^ ((r + 1) as u32 * 17 + c as u32 * 7));
            let bump = 1.0 + (n - 0.5) * rough;
            let p = center + Vec3::new(ca * sl * rx * bump, cl * ry * bump, sa * sl * rz * bump);
            let nrm = Vec3::new(ca * sl / rx, cl / ry, sa * sl / rz);
            m.vtx(p, nrm, col_k(cl, n), kind);
        }
    }
    let n_np = hash(seed.wrapping_mul(53));
    let np = m.vtx(
        center + Vec3::new(0.0, ry * (1.0 + (n_np - 0.5) * rough), 0.0),
        Vec3::Y,
        col_k(1.0, n_np),
        kind,
    );
    let (r1, r2) = (ring_start[0], ring_start[1]);
    for c in 0..cols {
        let c1 = (c + 1) % cols;
        let (a, b) = (c as u32, c1 as u32);
        m.tri_i(sp, r1 + b, r1 + a);
        m.tri_i(r1 + a, r1 + b, r2 + b);
        m.tri_i(r1 + a, r2 + b, r2 + a);
        m.tri_i(r2 + a, r2 + b, np);
    }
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
    match th.biome.key() {
        "sunset-coast" | "barcelona" | "north-sea-dunes" => Look::Coast,
        "coral-reef" => Look::Coral,
        "neon-city" | "london" | "tokyo" | "studio" => Look::City,
        "ice-pass" | "alps" | "styria" => Look::Snow,
        "polar-storm" | "iceland" => Look::Polar,
        "obsidian-dunes" | "dubai" | "nevada" => Look::Desert,
        "storm-cape" => Look::Storm,
        "amethyst-wastes" => Look::Crystal,
        "ceres-harbor" | "monaco" | "san-diego" | "venice" => Look::Harbor,
        "silicon-hills" | "great-wall" | "brazil-plateau" => Look::Hills,
        _ => Look::Forest,
    }
}

fn palm(mesh: &mut Mesh, base: Vec3, height: f32, seed: u32, th: &Theme) {
    let ang = hash(seed) * TAU_2;
    let bend_dir = Vec3::new(ang.cos(), 0.0, ang.sin());
    let side_dir = Vec3::new(-ang.sin(), 0.0, ang.cos());
    let bend = 0.45 + hash(seed + 5) * 1.15;
    let sway = (hash(seed + 9) - 0.5) * 0.6;
    let trunk = c3(mix3(th.rock, th.ground, 0.35), 1.15);
    let trunk_dark = c3(mix3(th.rock, th.ground, 0.25), 0.95);
    let trunk_hi = c3(mix3(th.rock, th.ground_hi, 0.45), 1.25);
    let leaf_dark = c3(mix3(th.prop, [0.02, 0.05, 0.02], 0.25), 0.92);
    let leaf = c3(mix3(th.prop, th.prop_hi, 0.45), 1.0);
    let leaf_hi = c3(mix3(th.prop, th.prop_hi, 0.75), 1.08);
    let leaf_spine = c3(mix3(th.prop, [0.02, 0.05, 0.02], 0.35), 0.86);
    // continuous bent trunk with an S-drift, flared root and banded bark rings
    let rows = 7usize;
    let sides = 6usize;
    let trunk_at = |t: f32| -> Vec3 {
        base + Vec3::Y * (height * t)
            + bend_dir * (bend * t * t) * 0.55
            + side_dir * (sway * bend * (std::f32::consts::PI * t).sin())
    };
    let tbase = mesh.verts.len() as u32;
    for r in 0..rows {
        let t = r as f32 / (rows - 1) as f32;
        let c = trunk_at(t);
        let flare = 1.0 + 0.42 * (1.0 - t).powi(3);
        let rad = (0.27 - 0.13 * t) * flare;
        let col = if r % 3 == 0 { trunk_dark } else if r % 2 == 0 { trunk } else { trunk_hi };
        for s in 0..sides {
            let a = s as f32 / sides as f32 * TAU_2;
            let (sa, ca) = a.sin_cos();
            mesh.vtx(c + Vec3::new(ca, 0.0, sa) * rad, Vec3::new(ca, 0.0, sa), col, 0.0);
        }
    }
    for r in 0..rows - 1 {
        for s in 0..sides {
            let s1 = (s + 1) % sides;
            let a = tbase + (r * sides + s) as u32;
            let b = tbase + (r * sides + s1) as u32;
            let c = tbase + ((r + 1) * sides + s1) as u32;
            let d = tbase + ((r + 1) * sides + s) as u32;
            mesh.quad_i(a, b, c, d);
        }
    }
    let top = trunk_at(1.0);
    let tip = mesh.vtx(top, Vec3::Y, trunk_hi, 0.0);
    let last = tbase + ((rows - 1) * sides) as u32;
    for s in 0..sides {
        mesh.tri_i(last + s as u32, last + ((s + 1) % sides) as u32, tip);
    }
    // two tiers of arching, folded fronds (upper short/upright, lower long/drooping).
    // Each frond: 5 stations x (edge, spine, edge) = 15 verts, 4 quads = 16 tris.
    let fronds = 17u32;
    for i in 0..fronds {
        let upper = i < 9;
        let a = i as f32 / fronds as f32 * TAU_2 + hash(seed + i) * 0.34 + if upper { 0.0 } else { 0.27 };
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = if upper {
            1.7 + hash(seed * 3 + i) * 0.8
        } else {
            2.15 + hash(seed * 3 + i) * 1.0
        };
        let droop = if upper {
            0.55 + hash(seed + 7 + i) * 0.45
        } else {
            1.05 + hash(seed + 7 + i) * 0.65
        };
        let arch = if upper { 0.85 } else { 0.72 };
        let wmax = (0.40 + hash(seed + 13 + i) * 0.14) * if upper { 0.9 } else { 1.08 };
        let col = if i % 3 == 0 { leaf_hi } else if i % 3 == 1 { leaf } else { leaf_dark };
        let col_edge = mix4(mix4(col, c3(th.prop, 1.0), 0.45), [0.0, 0.0, 0.0, 1.0], 0.08);
        let col_spine = mix4(col, leaf_spine, 0.45);
        let n_top = (Vec3::Y + dir * 0.30).normalize();
        let n_edge_r = (Vec3::Y + dir * 0.35 + side * 0.38).normalize();
        let n_edge_l = (Vec3::Y + dir * 0.35 - side * 0.38).normalize();
        let fb = mesh.verts.len() as u32;
        for k in 0..5usize {
            let t = k as f32 / 4.0;
            let c = top + dir * (len * t)
                + Vec3::Y * (arch * (std::f32::consts::PI * t * 0.8).sin() - droop * t * t);
            let w = wmax * (std::f32::consts::PI * (0.10 + 0.90 * t)).sin();
            let lift = 0.13 * (std::f32::consts::PI * t).sin();
            let edge = side * w + Vec3::Y * lift;
            let base_i = fb + (k * 3) as u32;
            mesh.vtx(c + edge, n_edge_r, col_edge, FOLIAGE_KIND);
            mesh.vtx(c - Vec3::Y * 0.025, n_top, if k == 4 { col } else { col_spine }, FOLIAGE_KIND);
            mesh.vtx(c - edge, n_edge_l, col_edge, FOLIAGE_KIND);
            let _ = base_i;
        }
        for k in 0..4u32 {
            let s = fb + k * 3;
            mesh.quad_i(s, s + 3, s + 4, s + 1);
            mesh.quad_i(s + 1, s + 4, s + 5, s + 2);
        }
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
    let glow = base + Vec3::Y * 6.74 + toward_road * 1.45;
    let tang = Vec3::new(toward_road.z, 0.0, -toward_road.x);
    let (gw, gd) = (0.21f32, 0.11f32);
    mesh.quad(
        glow - tang * gw - toward_road * gd - Vec3::Y * 0.05,
        glow + tang * gw - toward_road * gd - Vec3::Y * 0.05,
        glow + tang * gw + toward_road * gd - Vec3::Y * 0.05,
        glow - tang * gw + toward_road * gd - Vec3::Y * 0.05,
        Vec3::NEG_Y,
        c3(warm, 1.0),
        1.0,
        false,
    );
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

/// Oriented box in a horizontal frame (`r` = local +X, `fw` = local +Z) around origin `c`.
/// Emits the four walls plus optionally the top face (no bottom).
#[allow(clippy::too_many_arguments)]
fn rbox(
    m: &mut Mesh,
    r: Vec3,
    fw: Vec3,
    c: Vec3,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    z0: f32,
    z1: f32,
    col: [f32; 4],
    kind: f32,
    top: bool,
) {
    let p = |x: f32, y: f32, z: f32| c + r * x + Vec3::Y * y + fw * z;
    m.quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1), fw, col, kind, false);
    m.quad(p(x1, y0, z0), p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), -fw, col, kind, false);
    m.quad(p(x1, y0, z1), p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), r, col, kind, false);
    m.quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), -r, col, kind, false);
    if top {
        m.quad(p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), p(x0, y1, z0), Vec3::Y, col, kind, false);
    }
}

/// Neon-lit tower with a procedural window facade. `d` = lateral track offset, `base_y` = ground height.
fn building(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, w: f32, dep: f32, h: f32, col: [f32; 4], seed: u32, th: &Theme) {
    let r = hright(f);
    let fw = hfwd(f);
    let p0 = Vec3::new(f.pos.x, 0.0, f.pos.z);
    let c = p0 + r * d + Vec3::Y * base_y;
    let (hw, hd) = (w * 0.5, dep * 0.5);
    let p = |x: f32, y: f32, z: f32| c + r * x + Vec3::Y * y + fw * z;
    let hsh = |k: u32| hash(seed.wrapping_mul(37) ^ (k.wrapping_mul(29) + 3));
    let roof = [col[0] * 0.32, col[1] * 0.32, col[2] * 0.40, 1.0];
    let trim = [col[0] * 0.60 + 0.05, col[1] * 0.60 + 0.05, col[2] * 0.64 + 0.06, 1.0];
    let dark = c3(mix3(th.rock, [0.10, 0.11, 0.14], 0.4), 0.85);
    let metal = c3(mix3(th.building[1], th.rock, 0.55), 0.95);
    let sgn = if d > 0.0 { -1.0f32 } else { 1.0f32 };
    // stepped setback tiers: 1 podium for low sheds, 2-3 tiers for towers
    let tiers: usize = if h >= 38.0 && hsh(1) > 0.30 {
        3
    } else if h >= 14.0 {
        2
    } else {
        1
    };
    let mut y_lo = 0.0f32;
    let mut half_w = hd;
    let mut inset = 0.0f32;
    let mut first_hi = h;
    let (mut top_fr, mut top_hw) = (sgn * hw, hd);
    let (mut tx0, mut tx1, mut tz0, mut tz1) = (-hw, hw, -hd, hd);
    for ti in 0..tiers {
        let last = ti + 1 == tiers;
        let mut y_hi = if last {
            h
        } else if tiers == 2 {
            h * (0.58 + 0.16 * hsh(5))
        } else if ti == 0 {
            h * (0.44 + 0.10 * hsh(5))
        } else {
            h * (0.76 + 0.10 * hsh(6))
        };
        y_hi = y_hi.max(y_lo + 2.0).min(h);
        if ti > 0 {
            let room = ((hw - inset) * 2.0).max(1.0);
            inset += (hw * (0.14 + 0.16 * hsh(9 + ti as u32))).min(room * 0.28);
            half_w *= 0.84 + 0.12 * hsh(13 + ti as u32);
        } else {
            first_hi = y_hi;
        }
        let fr = sgn * (hw - inset).max(2.0);
        let fb = -sgn * hw;
        let (x0, x1) = (fr.min(fb), fr.max(fb));
        let (z0, z1) = (-half_w, half_w);
        let dw = x1 - x0;
        let sw = z1 - z0;
        let shade = 0.94 + 0.04 * ti as f32;
        let c_lo = [col[0] * shade, col[1] * shade, col[2] * shade, 1.0];
        m.quad_uv(
            p(x0, y_lo, z1), p(x1, y_lo, z1), p(x1, y_hi, z1), p(x0, y_hi, z1),
            fw, c_lo, BUILDING_KIND,
            [[0.0, y_lo], [sw, y_lo], [sw, y_hi], [0.0, y_hi]],
        );
        m.quad_uv(
            p(x1, y_lo, z0), p(x0, y_lo, z0), p(x0, y_hi, z0), p(x1, y_hi, z0),
            -fw, c_lo, BUILDING_KIND,
            [[0.0, y_lo], [sw, y_lo], [sw, y_hi], [0.0, y_hi]],
        );
        m.quad_uv(
            p(x1, y_lo, z1), p(x1, y_lo, z0), p(x1, y_hi, z0), p(x1, y_hi, z1),
            r, c_lo, BUILDING_KIND,
            [[0.0, y_lo], [dw, y_lo], [dw, y_hi], [0.0, y_hi]],
        );
        m.quad_uv(
            p(x0, y_lo, z0), p(x0, y_lo, z1), p(x0, y_hi, z1), p(x0, y_hi, z0),
            -r, c_lo, BUILDING_KIND,
            [[0.0, y_lo], [dw, y_lo], [dw, y_hi], [0.0, y_hi]],
        );
        if !last {
            // projecting cornice band between tiers (doubles as the terrace floor)
            let band = 0.22;
            rbox(m, r, fw, c, x0 - band, x1 + band, y_hi - 0.32, y_hi + 0.10, z0 - band, z1 + band, trim, 0.0, true);
        } else {
            // parapet rim + recessed roof slab
            rbox(m, r, fw, c, x0 - 0.18, x1 + 0.18, h - 0.65, h + 0.30, z0 - 0.18, z1 + 0.18, trim, 0.0, false);
            let (ix0, ix1) = (x0 + 0.20, x1 - 0.20);
            let (iz0, iz1) = (z0 + 0.18, z1 - 0.18);
            m.quad(
                p(ix0, h + 0.12, iz1), p(ix1, h + 0.12, iz1), p(ix1, h + 0.12, iz0), p(ix0, h + 0.12, iz0),
                Vec3::Y, roof, 0.0, false,
            );
            top_fr = fr;
            top_hw = half_w;
            tx0 = x0;
            tx1 = x1;
            tz0 = z0;
            tz1 = z1;
        }
        y_lo = y_hi;
    }
    // vertical pilasters framing the podium's road-facing wall
    {
        let x = sgn * (hw + 0.045);
        let (y0p, y1p) = (0.25f32, (first_hi - 0.45).max(1.0));
        for sz in [-1.0f32, 1.0] {
            let zc = sz * hd * 0.52;
            let (za, zb) = if sgn > 0.0 { (zc + 0.24, zc - 0.24) } else { (zc - 0.24, zc + 0.24) };
            m.quad(p(x, y0p, za), p(x, y0p, zb), p(x, y1p, zb), p(x, y1p, za), sgn * r, trim, 0.0, false);
        }
    }
    // street-level ledge / balcony slab on some taller buildings
    if h > 24.0 && hsh(47) > 0.35 {
        let ly = h * (0.30 + 0.12 * hsh(49));
        let (lx0, lx1) = if sgn > 0.0 { (hw - 0.15, hw + 0.55) } else { (-hw - 0.55, -hw + 0.15) };
        rbox(m, r, fw, c, lx0, lx1, ly - 0.16, ly + 0.10, -hd * 0.86, hd * 0.86, trim, 0.0, true);
    }
    // rooftop mechanical units
    let roof_y = h + 0.12;
    let top_w = tx1 - tx0;
    let top_d = tz1 - tz0;
    let units: u32 = if h > 26.0 { 2 } else { 1 };
    for u in 0..units {
        let sx = (top_w * (0.18 + 0.16 * hsh(53 + u))).max(0.7);
        let sz = (top_d * (0.16 + 0.14 * hsh(57 + u))).max(0.7);
        let ux = tx0 + sx * 0.5 + (top_w - sx).max(0.0) * (0.15 + 0.7 * hsh(61 + u));
        let uz = tz0 + sz * 0.5 + (top_d - sz).max(0.0) * (0.20 + 0.6 * hsh(67 + u));
        let uh = 0.7 + 1.6 * hsh(71 + u) * (0.55 + h / 80.0);
        let uc = if u == 0 { metal } else { dark };
        rbox(m, r, fw, c, ux - sx * 0.5, ux + sx * 0.5, roof_y, roof_y + uh, uz - sz * 0.5, uz + sz * 0.5, uc, 0.0, true);
    }
    // antenna + beacon on tall towers
    if h > 34.0 && hsh(37) > 0.25 {
        let ax = tx0 + top_w * (0.30 + 0.4 * hsh(79));
        let az = tz0 + top_d * (0.30 + 0.4 * hsh(83));
        let ah = 2.6 + hash(seed + 11) * 3.4;
        rbox(m, r, fw, c, ax - 0.09, ax + 0.09, roof_y, roof_y + ah, az - 0.09, az + 0.09, dark, 0.0, true);
        let by = roof_y + ah + 0.18;
        rbox(m, r, fw, c, ax - 0.18, ax + 0.18, by - 0.18, by + 0.18, az - 0.18, az + 0.18, rgba(1.0, 0.16, 0.2, 1.0), 1.0, true);
    }
    // neon accent line along the road-facing top edge + vertical corner strip
    let accents = [c3(th.neon_b, 1.0), c3(th.neon_a, 1.0), c3(mix3(th.sun_col, [1.0, 0.8, 0.4], 0.35), 1.05)];
    let acc = accents[(seed as usize) % accents.len()];
    let fx = top_fr + sgn * 0.06;
    let y0n = h - 1.15;
    let y1n = h - 0.8;
    if top_hw > 0.8 {
        m.quad_uv(
            p(fx, y0n, -top_hw + 0.4), p(fx, y0n, top_hw - 0.4), p(fx, y1n, top_hw - 0.4), p(fx, y1n, -top_hw + 0.4),
            sgn * r, acc, 1.0, [[0.0, 0.0], [top_hw * 2.0, 0.0], [top_hw * 2.0, 1.0], [0.0, 1.0]],
        );
        let cz = top_hw - 0.25;
        let cx = fx + sgn * 0.02;
        m.quad_uv(
            p(cx - 0.14 * sgn, 1.0, cz), p(cx + 0.14 * sgn, 1.0, cz),
            p(cx + 0.14 * sgn, y1n, cz), p(cx - 0.14 * sgn, y1n, cz),
            sgn * r, acc, 0.85,
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        );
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

/// A8 environment model (native height `src_h` m) placed at `center`, rotated by `yaw`
/// and uniformly scaled to `target_h`.
fn a8_prop(m: &mut Mesh, name: &str, src_h: f32, center: Vec3, yaw: f32, target_h: f32) -> bool {
    let s = target_h / src_h;
    let mat = Mat4::from_translation(center) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(s));
    props::with_model(name, |p| m.append_prop(p, &mat, None)).is_some()
}

/// A8 skyscrapers used as skyline prefabs: (model, native height m, native width m).
const A8_TOWERS: [(&str, f32, f32); 6] = [
    ("a8_shinjuku", 278.509, 148.666),
    ("a8_roppongi", 251.901, 119.52),
    ("a8_goverment", 267.477, 134.21),
    ("a8_cocoon", 392.519, 130.312),
    ("a8_tokyotower", 648.435, 98.62),
    ("a8_skytree", 661.76, 104.588),
];

/// Picks an A8 tower variant from `seed`, fitted to height `h` and lot width `w`.
fn a8_tower_prop(m: &mut Mesh, center: Vec3, face: Vec3, h: f32, w: f32, seed: u32) -> bool {
    let (name, src_h, src_w) = A8_TOWERS[(hash(seed.wrapping_mul(13).wrapping_add(7)) * 5.999) as usize];
    let s = (h / src_h).min((w * 1.12) / src_w);
    let yaw = face.x.atan2(face.z) + (hash(seed.wrapping_mul(7) + 3) - 0.5) * 0.7;
    let mat = Mat4::from_translation(center) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(s));
    props::with_model(name, |p| m.append_prop(p, &mat, None)).is_some()
}

/// Prefab (A8 skyscraper / Sculta warehouse or cabin) scaled to target height `h`.
/// Returns false when the procedural `building()` should be used instead.
fn building_prop(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, w: f32, h: f32, col: [f32; 4], look: Look, seed: u32) -> bool {
    let r = hright(f);
    let c = Vec3::new(f.pos.x, 0.0, f.pos.z) + r * d + Vec3::Y * base_y;
    let to_road = -r * d.signum();
    let tint = Some([col[0], col[1], col[2], 1.0]);
    match look {
        Look::Harbor | Look::Storm => {
            let mat = face_mat(c, to_road, (h / 11.2).clamp(0.55, 1.35));
            props::with_model("warehouse", |p| m.append_prop(p, &mat, tint)).is_some()
        }
        Look::Hills | Look::Forest => {
            let mat = face_mat(c, -to_road, (h / 6.0).clamp(0.62, 1.15));
            props::with_model("cabin", |p| m.append_prop(p, &mat, tint)).is_some()
        }
        Look::Coast | Look::City => {
            if h >= 22.0 && hash(seed * 5 + 1) > 0.25 {
                if a8_tower_prop(m, c, to_road, h, w, seed) {
                    return true;
                }
                if h >= 48.0 {
                    // legacy Sculta tower only when A8 models are unavailable
                    let mat = face_mat(c, -to_road, (h / 61.0).clamp(0.34, 1.25));
                    return props::with_model("tower", |p| m.append_prop(p, &mat, tint)).is_some();
                }
            }
            false
        }
        _ => false,
    }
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
    let lean = Vec3::new((hash(seed + 2) - 0.5) * 0.10 * h, 0.0, (hash(seed + 3) - 0.5) * 0.10 * h);
    let trunk_h = h * 0.52;
    let mid = base + Vec3::Y * (trunk_h * 0.55) + lean * 0.35;
    let top = base + Vec3::Y * trunk_h + lean;
    tube(m, base, mid, h * 0.032 + 0.07, h * 0.022 + 0.045, bark, bark_hi, 6, 0.0, 0.05);
    tube(m, mid, top, h * 0.022 + 0.045, h * 0.012 + 0.018, bark_hi, bark, 6, 0.0, 0.03);
    let col_rim = c3(mix3(th.prop, th.prop_hi, 0.20), 1.0);
    let col_mid = c3(mix3(th.prop, th.prop_hi, 0.48), 1.0);
    let col_apex = c3(mix3(th.prop, th.prop_hi, 0.80), 1.06);
    let snow_rim = rgba(0.80, 0.87, 0.96, 1.0);
    let snow_hi = rgba(0.95, 0.97, 1.0, 1.0);
    // 6 two-ring tiers: ragged drooping skirt + bright inner ring + apex,
    // with a snow load cap on the upper half.
    let tiers = 6usize;
    let sides = 8usize;
    for k in 0..tiers {
        let t = k as f32 / (tiers - 1) as f32;
        let y0 = base.y + h * (0.14 + t * 0.66);
        let tier_h = h * (0.25 - 0.10 * t);
        let r = h * (0.30 - 0.205 * t) * (0.88 + hash(seed + k as u32) * 0.24);
        if r < 0.05 {
            continue;
        }
        let cx = base.x + lean.x * t;
        let cz = base.z + lean.z * t;
        let rot = hash(seed + k as u32 * 3) * 0.7;
        let rim_c = if k % 2 == 0 { col_rim } else { mix4(col_rim, col_mid, 0.4) };
        let skirt = m.verts.len() as u32;
        for i in 0..sides {
            let a = i as f32 / sides as f32 * TAU_2 + rot;
            let (sa, ca) = a.sin_cos();
            let j = 0.84 + 0.30 * hash(seed + k as u32 * 17 + i as u32);
            let droop = (0.05 + 0.10 * hash(seed + k as u32 * 23 + i as u32)) * tier_h;
            let p = Vec3::new(cx + ca * r * j, y0 - droop, cz + sa * r * j);
            let n = Vec3::new(ca * tier_h, r, sa * tier_h);
            m.vtx(p, n, rim_c, FOLIAGE_KIND);
        }
        let midr = r * 0.56;
        let midy = y0 + tier_h * 0.46;
        let ring2 = m.verts.len() as u32;
        for i in 0..sides {
            let a = (i as f32 + 0.5) / sides as f32 * TAU_2 + rot;
            let (sa, ca) = a.sin_cos();
            let j = 0.90 + 0.18 * hash(seed + k as u32 * 29 + i as u32);
            let p = Vec3::new(cx + ca * midr * j, midy, cz + sa * midr * j);
            let n = Vec3::new(ca * tier_h, midr, sa * tier_h);
            m.vtx(p, n, if k % 3 == 0 { col_mid } else { col_rim }, FOLIAGE_KIND);
        }
        let apex = Vec3::new(cx, y0 + tier_h, cz);
        let ai = m.vtx(apex, Vec3::Y, col_apex, FOLIAGE_KIND);
        for i in 0..sides {
            let j = (i + 1) % sides;
            m.tri_i(skirt + i as u32, skirt + j as u32, ring2 + i as u32);
            m.tri_i(ring2 + i as u32, skirt + j as u32, ring2 + j as u32);
            m.tri_i(ring2 + i as u32, ring2 + j as u32, ai);
        }
        if snow {
            let sy = y0 + tier_h * 0.46;
            let sr = r * 0.66;
            let sh = tier_h * 0.58;
            let sring = m.verts.len() as u32;
            for i in 0..sides {
                let a = i as f32 / sides as f32 * TAU_2 + rot;
                let (sa, ca) = a.sin_cos();
                let j = 0.88 + 0.20 * hash(seed + k as u32 * 41 + i as u32);
                let p = Vec3::new(cx + ca * sr * j, sy, cz + sa * sr * j);
                let n = Vec3::new(ca * sh, sr, sa * sh);
                m.vtx(p, n, snow_rim, FOLIAGE_KIND);
            }
            let sai = m.vtx(Vec3::new(cx, y0 + tier_h + 0.03 * h, cz), Vec3::Y, snow_hi, FOLIAGE_KIND);
            for i in 0..sides {
                let j = (i + 1) % sides;
                m.tri_i(sring + i as u32, sring + j as u32, sai);
            }
        }
    }
}

fn tree(m: &mut Mesh, base: Vec3, h: f32, seed: u32, th: &Theme) {
    let bark = c3(mix3(th.rock, [0.20, 0.13, 0.08], 0.55), 0.95);
    let bark_hi = c3(mix3(th.ground, [0.24, 0.17, 0.10], 0.5), 1.0);
    let spread = 0.90 + hash(seed + 29) * 0.24;
    let trunk_h = h * (0.44 + hash(seed + 31) * 0.10);
    let trunk_top = base + Vec3::Y * trunk_h;
    tube(m, base, trunk_top, h * 0.040 + 0.06, h * 0.020 + 0.02, bark, bark_hi, 7, 0.0, 0.07);
    let col_lo = c3(mix3(th.prop, [0.015, 0.04, 0.015], 0.18), 0.95);
    let col_mid = c3(mix3(th.prop, th.prop_hi, 0.45), 1.0);
    let col_hi = c3(mix3(th.prop, th.prop_hi, 0.82), 1.08);
    let r = h * (0.270 + hash(seed) * 0.06) * spread;
    // two visible limbs reaching into the crown
    let limb_c = mix4(bark, bark_hi, 0.55);
    for k in 0..2u32 {
        let a = hash(seed + k * 19 + 3) * TAU_2;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let from = base + Vec3::Y * (trunk_h * (0.70 + 0.18 * k as f32));
        let to = from + dir * (r * (0.62 + 0.14 * hash(seed + k * 23 + 5))) + Vec3::Y * (h * (0.16 + 0.10 * k as f32));
        tube(m, from, to, h * 0.017 + 0.025, h * 0.008 + 0.012, bark_hi, limb_c, 4, 0.0, 0.04);
    }
    // central crown plus overlapping satellite lobes for a full, irregular silhouette
    blob(
        m,
        base + Vec3::new(0.0, h * (0.62 + hash(seed + 37) * 0.05), 0.0),
        r * 1.02,
        r * (0.78 + hash(seed + 41) * 0.16),
        r * 0.95,
        seed + 1,
        col_lo,
        col_hi,
        FOLIAGE_KIND,
        0.24,
    );
    let lobes = 6u32;
    for k in 0..lobes {
        let a = k as f32 / lobes as f32 * TAU_2 + hash(seed + k * 7) * 0.9;
        let rr = r * (0.46 + hash(seed + k * 11 + 3) * 0.24);
        let dist = r * (0.50 + hash(seed + k * 13 + 5) * 0.30);
        let cy = h * (0.40 + hash(seed + k * 17 + 9) * 0.40);
        let center = base + Vec3::new(a.cos() * dist, cy, a.sin() * dist);
        let cl = if k % 2 == 0 { col_mid } else { col_lo };
        let ch = if k % 2 == 0 { col_hi } else { col_mid };
        blob(
            m,
            center,
            rr,
            rr * (0.76 + hash(seed + k * 3 + 1) * 0.22),
            rr * (0.82 + hash(seed + k * 5 + 2) * 0.20),
            seed + k * 5 + 7,
            cl,
            ch,
            FOLIAGE_KIND,
            0.26,
        );
    }
}

fn bush(m: &mut Mesh, base: Vec3, s: f32, seed: u32, th: &Theme) {
    let col = c3(mix3(th.prop, th.prop_hi, 0.35), 1.0);
    let hi = c3(mix3(th.prop, th.prop_hi, 0.82), 1.06);
    let c0 = base + Vec3::Y * (s * 0.52);
    blob(m, c0, s * 0.74, s * 0.58, s * 0.70, seed + 1, col, hi, FOLIAGE_KIND, 0.28);
    for k in 0..4u32 {
        let a = k as f32 / 4.0 * TAU_2 + hash(seed + k * 7) * 0.9;
        let dist = s * (0.42 + hash(seed + k * 11 + 2) * 0.22);
        let rr = s * (0.36 + hash(seed + k * 13 + 4) * 0.16);
        let cy = s * (0.26 + hash(seed + k * 17 + 6) * 0.28);
        blob(
            m,
            base + Vec3::new(a.cos() * dist, cy, a.sin() * dist),
            rr,
            rr * 0.84,
            rr * 0.90,
            seed + 7 + k * 5,
            col,
            hi,
            FOLIAGE_KIND,
            0.30,
        );
    }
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
        let col = cols[(seed as usize + k as usize) % 3];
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
        soft_box(m, base + Vec3::Y * (s * 0.38) + lean * 0.5, Vec3::new(s * 0.15, s * 0.38, s * 0.15), c);
        soft_box(m, base + Vec3::Y * (s * 0.78) + lean, Vec3::new(s * 0.3, s * 0.14, s * 0.3), c);
    }
}

/// Indexed rounded-normal box (8 shared verts, 12 tris) for small organic props.
fn soft_box(m: &mut Mesh, center: Vec3, half: Vec3, col: [f32; 4]) {
    let base = m.verts.len() as u32;
    for i in 0..8u32 {
        let s = Vec3::new(
            if i & 1 == 0 { -1.0 } else { 1.0 },
            if i & 2 == 0 { -1.0 } else { 1.0 },
            if i & 4 == 0 { -1.0 } else { 1.0 },
        );
        let p = center + Vec3::new(s.x * half.x, s.y * half.y, s.z * half.z);
        m.vtx(p, s.normalize(), col, 0.0);
    }
    for f in [[0u32, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]] {
        m.quad_i(base + f[0], base + f[1], base + f[2], base + f[3]);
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

/// Indexed cone: shared rim ring + apex (sides + 1 verts, sides tris).
fn cone(m: &mut Mesh, base: Vec3, r: f32, h: f32, col: [f32; 4], sides: usize) {
    let ring = m.verts.len() as u32;
    for i in 0..sides {
        let a = i as f32 / sides as f32 * TAU_2;
        let (sa, ca) = a.sin_cos();
        let p = base + Vec3::new(ca * r, 0.0, sa * r);
        m.vtx(p, Vec3::new(ca * h, r, sa * h), col, 0.0);
    }
    let ai = m.vtx(base + Vec3::Y * h, Vec3::Y, col, 0.0);
    for i in 0..sides {
        m.tri_i(ring + i as u32, ring + ((i + 1) % sides) as u32, ai);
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

/// Which sides of the road carry a raised shelf (`left`, `right`).
fn shelf_sides(look: Look) -> (bool, bool) {
    match look {
        Look::Coast | Look::Harbor => (true, false),
        Look::City | Look::Desert | Look::Hills | Look::Forest => (true, true),
        Look::Snow | Look::Polar | Look::Coral | Look::Storm | Look::Crystal => (false, false),
    }
}

fn shelf_shape(city: bool) -> &'static [(f32, f32)] {
    if city {
        &[
            (0.0, 0.0), (1.2, -0.05), (2.0, 0.14), (2.8, 0.24), (6.0, 0.24), (10.6, 0.26),
            (11.4, 0.36), (24.0, 0.36), (38.0, 0.36), (52.0, 0.34), (58.0, 0.26),
            (60.2, -1.4), (61.0, -6.0),
        ]
    } else {
        &[
            (0.0, 0.0), (1.1, -0.04), (2.2, 0.0), (4.0, 0.08), (6.5, 0.18), (9.0, 0.32),
            (13.0, 0.54), (18.0, 0.80), (25.0, 1.14), (32.0, 1.47), (41.0, 1.78),
            (50.0, 2.06), (61.0, 2.26), (72.0, 2.35), (82.0, 2.18), (92.0, 1.90), (100.0, -6.0),
        ]
    }
}

fn interp_shape(shape: &[(f32, f32)], x: f32) -> f32 {
    if x <= shape[0].0 {
        return shape[0].1;
    }
    let mut base = shape.last().unwrap().1;
    for w in shape.windows(2) {
        if x >= w[0].0 && x <= w[1].0 {
            let t = ((x - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            base = w[0].1 + (w[1].1 - w[0].1) * t;
            break;
        }
    }
    base
}

/// Shelf profile height relative to the track frame, excluding rolling terrain.
fn shelf_base(look: Look, extra: f32) -> f32 {
    let city = matches!(look, Look::Coast | Look::City | Look::Harbor);
    interp_shape(shelf_shape(city), extra.max(0.0))
}

/// Terrain height (relative to the track frame) on a shelf side, `extra` metres from the road edge.
fn shelf_height(look: Look, extra: f32, s: f32, len: f32) -> f32 {
    shelf_base(look, extra) + terrain_roll(look, extra, s, len)
}

/// Usable shelf width (metres beyond the road edge) on `side` before the profile folds over
/// inside a turn. Infinite on straight sections and the outside of every corner.
fn shelf_cap(curv: f32, side: f32) -> f32 {
    let k = (curv * side).max(0.0);
    if k < 1e-5 {
        f32::INFINITY
    } else {
        (0.80 / k - ROAD_HALF).max(0.4)
    }
}

const NAT_SHALLOW: &[(f32, f32)] = &[
    (0.0, 0.0), (1.2, -0.05), (2.2, -0.10), (3.2, -0.22), (5.0, -0.38), (7.0, -0.56),
    (9.0, -0.78), (11.5, -1.05), (14.0, -1.45), (16.5, -1.85), (19.0, -2.30), (23.0, -3.80),
    (28.0, -6.0),
];

const NAT_DEEP: &[(f32, f32)] = &[
    (0.0, 0.0), (1.0, -0.06), (1.8, -0.12), (2.6, -0.26), (3.4, -0.42), (4.8, -0.75),
    (6.0, -1.05), (7.2, -1.38), (8.4, -1.65), (9.4, -2.05), (10.5, -2.70), (11.5, -4.10),
    (12.5, -6.0),
];

fn natural_drop(extra: f32, shallow: bool) -> f32 {
    interp_shape(if shallow { NAT_SHALLOW } else { NAT_DEEP }, extra.max(0.0))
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
        let _ = look;
        let cols = [g0, g1, edge, g1, g1, g1, gm, mid, mid_d, ground, gm, mid_d, deep];
        shape.iter().enumerate().map(|(i, &(e, d))| (half + e, d, cols[i])).collect()
    } else {
        let cols = [
            g0, g1, g1, merge(g1, gm, 0.3), merge(g1, gm, 0.6), gm, merge(gm, mid, 0.45), mid,
            c3(mix3(th.ground, th.ground_hi, 0.60), 1.0), c3(mix3(th.ground, th.ground_hi, 0.72), 1.0),
            c3(mix3(th.ground, th.ground_hi, 0.62), 1.0), g1, merge(g1, gm, 0.5), gm,
            merge(gm, deep, 0.35), merge(gm, deep, 0.65), deep,
        ];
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
        let cols = [sand, sand_mid, sand, sand_mid, sand, sand_mid, sand, sand_mid, sand, sand_mid, wet, wet, deep];
        NAT_SHALLOW.iter().enumerate().map(|(i, &(e, d))| (half + e, d, cols[i])).collect()
    } else {
        let cols = [sand, sand_mid, sand, sand_mid, sand, sand_mid, sand, sand_mid, sand, wet, wet, rock_dark, deep];
        NAT_DEEP.iter().enumerate().map(|(i, &(e, d))| (half + e, d, cols[i])).collect()
    }
}

fn clear_of_track(track: &Track, x: f32, z: f32, margin: f32) -> bool {
    (0..160).all(|i| {
        let p = track.center(i as f32 / 160.0 * track.length);
        let (dx, dz) = (p.x - x, p.z - z);
        dx * dx + dz * dz > margin * margin
    })
}

/// Like `clear_of_track`, but ignores track legs within 80 m of station `s`
/// (a roadside landmark is supposed to sit next to its own stretch of road).
fn clear_elsewhere(track: &Track, s: f32, x: f32, z: f32, margin: f32) -> bool {
    let len = track.length;
    (0..160).all(|k| {
        let sk = k as f32 / 160.0 * len;
        let ds = (sk - s).abs();
        if ds.min(len - ds) < 80.0 {
            return true;
        }
        let p = track.center(sk);
        let (dx, dz) = (p.x - x, p.z - z);
        dx * dx + dz * dz > margin * margin
    })
}

fn put_local(m: &mut Mesh, l: &Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32) {
    let model = frame_mat(f) * Mat4::from_translation(Vec3::new(d, base_y, 0.0));
    m.append(l, &model, None);
}

fn gable_roof(l: &mut Mesh, cx: f32, cz: f32, w: f32, dep: f32, y: f32, rise: f32, col: [f32; 4], kind: f32) {
    let (hw, hd) = (w * 0.5, dep * 0.5);
    let l0 = Vec3::new(cx - hw, y, cz + hd);
    let r0 = Vec3::new(cx + hw, y, cz + hd);
    let l1 = Vec3::new(cx - hw, y, cz - hd);
    let r1 = Vec3::new(cx + hw, y, cz - hd);
    let t0 = Vec3::new(cx, y + rise, cz + hd);
    let t1 = Vec3::new(cx, y + rise, cz - hd);
    l.quad(l0, l1, t1, t0, Vec3::new(-rise, hw, 0.0), col, kind, false);
    l.quad(r0, t0, t1, r1, Vec3::new(rise, hw, 0.0), col, kind, false);
    l.tri(l0, t0, r0, Vec3::Z, col, kind, false);
    l.tri(r1, t1, l1, Vec3::NEG_Z, col, kind, false);
}

struct Site {
    f: virazh_sim::Frame,
    s: f32,
    side: f32,
    extra: f32,
    pos: Vec3,
    ground: f32,
}

fn outer_side(f: &virazh_sim::Frame, fallback: f32) -> f32 {
    if f.curvature > 0.002 {
        -1.0
    } else if f.curvature < -0.002 {
        1.0
    } else {
        fallback
    }
}

fn shelf_ground(look: Look, f: &virazh_sim::Frame, s: f32, len: f32, side: f32, extra: f32) -> Option<f32> {
    let (ls, rs) = shelf_sides(look);
    let ok = if side < 0.0 { ls } else { rs };
    if ok && extra > 1.5 && extra < shelf_cap(f.curvature, side) - 1.5 {
        Some(f.pos.y + shelf_height(look, extra, s, len))
    } else {
        None
    }
}

fn pick_site(track: &Track, fracs: &[f32], extras: &[f32], radius: f32) -> Option<Site> {
    let look = look_of(&track.theme);
    for (fi, &frac) in fracs.iter().enumerate() {
        let s = track.length * frac;
        let f = track.frame(s);
        let a = outer_side(&f, if fi % 2 == 0 { 1.0 } else { -1.0 });
        for &side in &[a, -a] {
            for &extra in extras {
                if let Some(ground) = shelf_ground(look, &f, s, track.length, side, extra) {
                    let p = f.pos + f.right * (side * (track.half_width + extra));
                    if clear_elsewhere(track, s, p.x, p.z, radius) {
                        return Some(Site { f, s, side, extra, pos: p, ground });
                    }
                }
            }
        }
    }
    None
}

fn pseudo_frame(p: Vec3) -> virazh_sim::Frame {
    virazh_sim::Frame {
        pos: Vec3::new(p.x, 0.0, p.z),
        tangent: Vec3::Z,
        right: Vec3::X,
        up: Vec3::Y,
        bank: 0.0,
        curvature: 0.0,
    }
}

// ---------------------------------------------------------------------------
// A8 environment landmarks and their cheap procedural fallbacks
// ---------------------------------------------------------------------------

fn tower_fallback(m: &mut Mesh, base: Vec3, h: f32, col: [f32; 4], seed: u32, th: &Theme) {
    let w = h * 0.20 + 9.0;
    let f = pseudo_frame(base);
    building(m, &f, 0.0, base.y, w, w * 0.9, h, col, seed, th);
}

fn statue_fallback(m: &mut Mesh, base: Vec3, h: f32, th: &Theme, wide: bool, seed: u32) {
    let stone = c3(mix3(th.rock_hi, th.ground_hi, 0.25), 1.0);
    let stone_d = c3(mix3(th.rock, [0.30, 0.28, 0.24], 0.4), 1.0);
    let gold = c3(mix3(th.sun_col, [0.95, 0.74, 0.30], 0.55), 1.0);
    let sx = if wide { 0.34 } else { 0.26 };
    m.box_at(base + Vec3::Y * (h * 0.08), Vec3::new(h * sx, h * 0.08, h * sx * 0.8), stone_d, 0.0, false);
    let ped = base + Vec3::Y * (h * 0.16);
    let top = ped + Vec3::Y * (h * 0.54);
    tube(m, ped, top, h * 0.20, h * 0.13, stone, stone_d, 9, 0.0, 0.08);
    blob(m, ped + Vec3::Y * (h * 0.46), h * 0.23, h * 0.19, h * 0.19, seed, stone, c3([1.0, 0.98, 0.9], 1.0), 0.0, 0.12);
    blob(m, ped + Vec3::Y * (h * 0.68), h * 0.105, h * 0.125, h * 0.105, seed + 3, stone, gold, 0.0, 0.10);
    cone(m, ped + Vec3::Y * (h * 0.78), h * 0.05, h * 0.10, gold, 6);
}

fn fountain_fallback(m: &mut Mesh, base: Vec3, h: f32, th: &Theme) {
    let stone = c3(mix3([0.74, 0.70, 0.62], th.rock_hi, 0.25), 1.0);
    let stone_d = c3(mix3([0.48, 0.45, 0.40], th.rock, 0.3), 1.0);
    let water = c3([0.56, 0.80, 0.92], 1.0);
    let w = c3([0.82, 0.92, 1.0], 1.0);
    tube(m, base, base + Vec3::Y * (h * 0.16), h * 0.54, h * 0.49, stone_d, stone, 12, 0.0, 0.0);
    tube(m, base + Vec3::Y * (h * 0.16), base + Vec3::Y * (h * 0.185), h * 0.47, h * 0.47, water, water, 12, 0.0, 0.0);
    tube(m, base + Vec3::Y * (h * 0.18), base + Vec3::Y * (h * 0.46), h * 0.10, h * 0.07, stone, stone_d, 8, 0.0, 0.10);
    tube(m, base + Vec3::Y * (h * 0.46), base + Vec3::Y * (h * 0.55), h * 0.28, h * 0.24, stone, stone_d, 10, 0.0, 0.0);
    tube(m, base + Vec3::Y * (h * 0.55), base + Vec3::Y * (h * 0.92), h * 0.055, h * 0.015, water, w, 6, GLASS_KIND, 0.0);
}

fn subway_fallback(m: &mut Mesh, base: Vec3, to_road: Vec3, th: &Theme) {
    let r = Vec3::Y.cross(to_road).normalize_or_zero();
    let steel = c3(mix3(th.building[1], [0.35, 0.38, 0.42], 0.5), 0.95);
    let dark = c3(th.rock, 0.7);
    rbox(m, r, to_road, base, -1.6, 1.6, 0.0, 2.4, -2.6, 2.6, dark, 0.0, false);
    rbox(m, r, to_road, base, -1.9, 1.9, 2.4, 2.75, -2.9, 2.9, steel, 0.0, true);
    let glow = c3(mix3(th.accent, [1.0, 0.85, 0.5], 0.4), 1.0);
    let p = |x: f32, y: f32, z: f32| base + r * x + Vec3::Y * y + to_road * z;
    m.quad(p(-1.2, 2.6, 2.64), p(1.2, 2.6, 2.64), p(1.2, 3.25, 2.88), p(-1.2, 3.25, 2.88), to_road, glow, 1.0, false);
}

fn mailbox_fallback(m: &mut Mesh, base: Vec3, _th: &Theme) {
    let red = c3([0.78, 0.08, 0.07], 1.0);
    let dark = c3([0.10, 0.08, 0.08], 1.0);
    m.box_at(base + Vec3::Y * 0.70, Vec3::new(0.28, 0.70, 0.28), red, 0.0, false);
    m.box_at(base + Vec3::Y * 1.42, Vec3::new(0.33, 0.05, 0.33), dark, 0.0, false);
    m.box_at(base + Vec3::Y * 1.52, Vec3::new(0.11, 0.09, 0.11), red, 0.0, false);
}

fn lifeguard_fallback(m: &mut Mesh, base: Vec3, to_road: Vec3, th: &Theme) {
    let r = Vec3::Y.cross(to_road).normalize_or_zero();
    let wood = c3(mix3(th.rock, [0.62, 0.48, 0.30], 0.6), 1.05);
    let white = c3([0.88, 0.88, 0.84], 1.0);
    let red = c3([0.82, 0.16, 0.12], 1.0);
    rbox(m, r, to_road, base, -1.2, 1.2, 1.5, 1.8, -1.0, 1.0, wood, 0.0, true);
    rbox(m, r, to_road, base, -0.85, 0.85, 1.8, 3.4, -0.75, 0.75, white, 0.0, true);
    rbox(m, r, to_road, base, -1.1, 1.1, 3.4, 3.65, -1.0, 1.0, red, 0.0, true);
}

fn bamboo_fallback(m: &mut Mesh, base: Vec3, along: Vec3, th: &Theme) {
    let bamboo = c3(mix3(th.prop_hi, [0.55, 0.52, 0.24], 0.45), 1.0);
    let r = Vec3::Y.cross(along).normalize_or_zero();
    for k in 0..4u32 {
        let c = base + along * ((k as f32 - 1.5) * 1.15);
        let p0 = c - along * 0.16 + r * 0.04;
        let p1 = c + along * 0.16 + r * 0.04;
        m.quad(p0, p1, p1 + Vec3::Y * 1.25, p0 + Vec3::Y * 1.25, r, bamboo, 0.0, false);
        m.quad(p1, p0, p0 + Vec3::Y * 1.25, p1 + Vec3::Y * 1.25, -r, bamboo, 0.0, false);
    }
}

fn china_statues(m: &mut Mesh, track: &Track, th: &Theme) {
    if let Some(site) = pick_site(track, &[0.50, 0.72, 0.30, 0.88], &[40.0, 30.0, 48.0], 28.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let to_road = -site.f.right * site.side;
        let yaw = to_road.x.atan2(to_road.z);
        if !a8_prop(m, "a8_buddha", 165.339, base, yaw, 26.0) {
            statue_fallback(m, base, 26.0, th, true, 3);
        }
    }
    if let Some(site) = pick_site(track, &[0.78, 0.22, 0.58, 0.36], &[34.0, 42.0, 26.0], 22.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let to_road = -site.f.right * site.side;
        let yaw = to_road.x.atan2(to_road.z);
        if !a8_prop(m, "a8_bodhisattva", 48.675, base, yaw, 15.0) {
            statue_fallback(m, base, 15.0, th, false, 9);
        }
    }
}

fn barcelona_props(m: &mut Mesh, track: &Track, th: &Theme) {
    let half = track.half_width;
    let look = look_of(&track.theme);
    for (i, &frac) in [0.24f32, 0.56, 0.80].iter().enumerate() {
        let s = track.length * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 7.2;
        let Some(gy) = shelf_ground(look, &f, s, track.length, side, extra) else { continue };
        let base = Vec3::new(f.pos.x, gy, f.pos.z) + f.right * (side * (half + extra));
        let to_road = -f.right * side;
        let yaw = to_road.x.atan2(to_road.z);
        if !a8_prop(m, "a8_lifeguard", 8.822, base, yaw, 4.4) {
            lifeguard_fallback(m, base, to_road, th);
        }
    }
}

// ---------------------------------------------------------------------------
// Track landmarks (original A8 maps, ids 11..22)
// ---------------------------------------------------------------------------

fn chalet(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, seed: u32, th: &Theme) {
    let wood = c3(mix3([0.36, 0.23, 0.13], th.building[1], 0.25), 1.0);
    let wood_d = c3([0.20, 0.13, 0.08], 1.0);
    let plaster = c3(mix3([0.88, 0.84, 0.76], th.ground_hi, 0.2), 1.0);
    let roof_col = c3([0.22, 0.15, 0.12], 1.0);
    let snow = [0.88, 0.92, 0.98, 1.0];
    let warm = c3([1.0, 0.82, 0.45], 1.0);
    let mut l = Mesh::new();
    let w = 7.0 + hash(seed) * 1.6;
    let dep = 8.0 + hash(seed + 1) * 2.0;
    l.box_at(Vec3::new(0.0, 1.0, 0.0), Vec3::new(w * 0.5 + 0.15, 1.0, dep * 0.5 + 0.15), c3(th.rock, 0.9), 0.0, false);
    l.box_at(Vec3::new(0.0, 3.4, 0.0), Vec3::new(w * 0.5, 1.9, dep * 0.5), plaster, 0.0, false);
    for y in [1.9f32, 3.0, 4.9] {
        l.box_at(Vec3::new(w * 0.5 + 0.06, y, 0.0), Vec3::new(0.08, 0.12, dep * 0.5 + 0.06), wood, 0.0, false);
        l.box_at(Vec3::new(-w * 0.5 - 0.06, y, 0.0), Vec3::new(0.08, 0.12, dep * 0.5 + 0.06), wood, 0.0, false);
    }
    let sgn = if d > 0.0 { -1.0f32 } else { 1.0f32 };
    l.box_at(Vec3::new(sgn * (w * 0.5 + 0.75), 3.15, 0.0), Vec3::new(0.7, 0.12, dep * 0.42), wood, 0.0, false);
    l.box_at(Vec3::new(sgn * (w * 0.5 + 1.38), 3.75, 0.0), Vec3::new(0.08, 0.45, dep * 0.42), wood, 0.0, false);
    for k in 0..3 {
        let z = (k as f32 - 1.0) * dep * 0.24;
        l.box_at(Vec3::new(sgn * (w * 0.5 + 0.06), 3.55, z), Vec3::new(0.08, 0.55, 0.62), warm, 0.85, false);
    }
    l.box_at(Vec3::new(sgn * (w * 0.5 + 0.05), 1.15, 0.0), Vec3::new(0.07, 0.85, 0.6), wood_d, 0.0, false);
    let (eave, rise) = (5.25, 2.6);
    gable_roof(&mut l, 0.0, 0.0, w + 1.8, dep + 1.6, eave, rise, roof_col, 0.0);
    gable_roof(&mut l, 0.0, 0.0, w + 0.2, dep + 1.1, eave + 0.45, rise - 0.35, snow, 0.0);
    l.box_at(Vec3::new(w * 0.22, eave + rise * 0.65, -dep * 0.22), Vec3::new(0.42, 1.35, 0.42), c3(th.rock, 0.85), 0.0, false);
    l.box_at(Vec3::new(w * 0.22, eave + rise * 0.65 + 1.38, -dep * 0.22), Vec3::new(0.55, 0.14, 0.55), snow, 0.0, false);
    put_local(m, &l, f, d, base_y);
}

fn alps_chalets(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    let half = track.half_width;
    let snow = [0.86, 0.90, 0.97, 1.0];
    for i in 0..8u32 {
        let s = len * (i as f32 + 0.25 + hash(i * 7 + 5) * 0.5) / 8.0;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 24.0 + hash(i * 11 + 2) * 16.0;
        let d = side * (half + extra);
        let p = f.pos + f.right * d;
        if !clear_of_track(track, p.x, p.z, 17.0) {
            continue;
        }
        let base_y = f.pos.y + 0.55;
        blob(
            m,
            Vec3::new(p.x, base_y - 8.2, p.z),
            17.0 + hash(i * 3 + 1) * 5.0,
            8.8,
            17.0 + hash(i * 5 + 3) * 5.0,
            i * 13 + 2,
            c3(mix3(th.rock, th.ground, 0.45), 0.95),
            snow,
            ROCK_KIND,
            0.25,
        );
        chalet(m, &f, d, base_y, i * 17 + 3, th);
    }
}

fn sagrada(m: &mut Mesh, base: Vec3, th: &Theme) {
    let stone = c3(mix3([0.70, 0.55, 0.36], th.rock_hi, 0.3), 1.04);
    let stone_d = c3(mix3([0.52, 0.40, 0.27], th.rock, 0.35), 0.95);
    let gold = c3([1.0, 0.8, 0.3], 1.0);
    let warm = [1.0, 0.86, 0.55, 1.0];
    m.box_at(base + Vec3::new(0.0, 8.0, 0.0), Vec3::new(13.0, 8.0, 21.0), stone_d, 0.0, false);
    m.box_at(base + Vec3::new(0.0, 16.6, 0.0), Vec3::new(13.8, 0.8, 21.8), stone, 0.0, false);
    tube(m, base + Vec3::Y * 3.0, base + Vec3::Y * 16.5, 9.5, 8.0, stone_d, stone, 10, 0.0, 0.0);
    let towers: [(f32, f32, f32, f32); 12] = [
        (-13.0, 19.0, 74.0, 3.1),
        (13.0, 19.0, 80.0, 3.1),
        (-13.0, 6.0, 92.0, 3.4),
        (13.0, 6.0, 98.0, 3.4),
        (-13.0, -7.0, 86.0, 3.2),
        (13.0, -7.0, 90.0, 3.2),
        (-13.0, -19.0, 70.0, 2.9),
        (13.0, -19.0, 76.0, 2.9),
        (0.0, 21.0, 108.0, 4.0),
        (0.0, 9.0, 114.0, 4.2),
        (0.0, -4.0, 104.0, 4.0),
        (0.0, -16.0, 88.0, 3.4),
    ];
    for (k, &(x, z, h, r)) in towers.iter().enumerate() {
        let b = base + Vec3::new(x, 0.0, z);
        let shade = if k % 2 == 0 { stone } else { stone_d };
        let knot = h * (0.55 + hash(k as u32 + 3) * 0.05);
        m.box_at(b + Vec3::Y * (knot * 0.5), Vec3::new(r, knot * 0.5, r), shade, 0.0, false);
        tube(m, b + Vec3::Y * knot, b + Vec3::Y * (h - 18.0), r * 1.04, r * 0.82, shade, stone, 8, 0.0, 0.0);
        for j in 0..3 {
            let yy = knot + (h - 18.0 - knot) * (0.35 + j as f32 * 0.22);
            let w = r * 1.2;
            m.box_at(b + Vec3::new(0.0, yy, w), Vec3::new(r * 0.42, 1.1, 0.12), stone_d, 0.0, false);
            m.box_at(b + Vec3::new(0.0, yy, -w), Vec3::new(r * 0.42, 1.1, 0.12), stone_d, 0.0, false);
            m.box_at(b + Vec3::new(w, yy, 0.0), Vec3::new(0.12, 1.1, r * 0.42), stone_d, 0.0, false);
            m.box_at(b + Vec3::new(-w, yy, 0.0), Vec3::new(0.12, 1.1, r * 0.42), stone_d, 0.0, false);
        }
        cone(m, b + Vec3::Y * (h - 18.0), r * 0.95, 18.0, stone, 8);
        m.box_at(b + Vec3::Y * (h + 1.2), Vec3::new(0.28, 1.4, 0.28), warm, 1.0, false);
        m.box_at(b + Vec3::Y * (h + 1.6), Vec3::new(1.1, 0.2, 0.2), gold, 0.9, false);
        m.box_at(b + Vec3::Y * (h + 1.6), Vec3::new(0.2, 0.2, 1.1), gold, 0.9, false);
    }
    for k in 0..5 {
        let z = (k as f32 - 2.0) * 8.0;
        m.box_at(base + Vec3::new(13.1, 4.0, z), Vec3::new(0.12, 4.6, 1.6), warm, 0.55, false);
        m.box_at(base + Vec3::new(-13.1, 4.0, z), Vec3::new(0.12, 4.6, 1.6), warm, 0.55, false);
    }
}

fn great_wall(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    let half = track.half_width;
    let stone = c3(mix3([0.58, 0.56, 0.48], th.rock_hi, 0.25), 1.0);
    let stone_d = c3([0.42, 0.41, 0.36], 1.0);
    let roof = c3(mix3([0.16, 0.25, 0.20], th.building[1], 0.3), 1.0);
    let red = c3([0.82, 0.14, 0.1], 1.0);
    let seg = 6.0f32;
    for &(a, b) in &[(0.12f32, 0.44f32), (0.58, 0.90)] {
        let s0 = len * a;
        let s1 = len * b;
        let f_mid = track.frame((s0 + s1) * 0.5);
        let side = outer_side(&f_mid, -1.0);
        let n = ((s1 - s0) / seg).ceil() as u32;
        for i in 0..n {
            let s = s0 + i as f32 * seg;
            let f = track.frame(s);
            let extra = 30.0 + (s * 0.012).sin() * 3.5;
            let d = side * (half + extra);
            let p = f.pos + f.right * d;
            if !clear_of_track(track, p.x, p.z, 11.0) {
                continue;
            }
            let gy = f.pos.y + shelf_height(Look::Hills, extra, s, len);
            let base_rel = gy - f.pos.y;
            let mut l = Mesh::new();
            l.box_at(Vec3::new(0.0, 2.3, 0.0), Vec3::new(1.7, 3.5, seg * 0.56), stone, 0.0, false);
            // one long crenel per side per segment; gaps between segments read as battlements
            l.box_at(Vec3::new(-1.15, 6.3, 0.0), Vec3::new(0.62, 0.55, seg * 0.30), stone_d, 0.0, false);
            l.box_at(Vec3::new(1.15, 6.3, 0.0), Vec3::new(0.62, 0.55, seg * 0.30), stone_d, 0.0, false);
            // walkway strip as a single top quad
            l.quad(
                Vec3::new(-0.85, 6.05, seg * 0.55),
                Vec3::new(0.85, 6.05, seg * 0.55),
                Vec3::new(0.85, 6.05, -seg * 0.55),
                Vec3::new(-0.85, 6.05, -seg * 0.55),
                Vec3::Y,
                stone_d,
                0.0,
                false,
            );
            if i % 11 == 0 {
                l.box_at(Vec3::new(0.0, 4.6, 0.0), Vec3::new(3.0, 4.6, 3.0), stone, 0.0, false);
                l.box_at(Vec3::new(0.0, 9.5, 0.0), Vec3::new(3.3, 0.5, 3.3), stone_d, 0.0, false);
                l.box_at(Vec3::new(0.0, 10.6, 0.0), Vec3::new(2.6, 1.3, 2.6), stone, 0.0, false);
                for sx in [-2.7f32, 2.7] {
                    for sz in [-2.7f32, 2.7] {
                        l.box_at(Vec3::new(sx, 12.3, sz), Vec3::new(0.35, 0.45, 0.35), stone_d, 0.0, false);
                    }
                }
                // dark window slits as flat quads on the two long faces
                for sgn in [-1.0f32, 1.0] {
                    let nx = Vec3::X * sgn;
                    let c = c3([0.07, 0.07, 0.08], 1.0);
                    let p = Vec3::new(sgn * 3.03, 5.0, 0.0);
                    l.quad(
                        p - Vec3::Z * 0.7 - Vec3::Y * 1.7,
                        p + Vec3::Z * 0.7 - Vec3::Y * 1.7,
                        p + Vec3::Z * 0.7 + Vec3::Y * 1.7,
                        p - Vec3::Z * 0.7 + Vec3::Y * 1.7,
                        nx,
                        c,
                        0.0,
                        false,
                    );
                }
                gable_roof(&mut l, 0.0, 0.0, 6.4, 6.4, 11.95, 2.3, roof, 0.0);
                l.box_at(Vec3::new(0.0, 16.0, 0.0), Vec3::new(0.07, 2.2, 0.07), stone_d, 0.0, false);
                l.box_at(Vec3::new(0.7, 17.4, 0.0), Vec3::new(0.65, 0.42, 0.04), red, 0.2, false);
            }
            put_local(m, &l, &f, d, base_rel);
        }
    }
}

fn dubai_towers(m: &mut Mesh, track: &Track, th: &Theme) {
    let glass_cols = [
        c3(mix3(th.building[0], [0.42, 0.58, 0.78], 0.6), 1.0),
        c3(mix3(th.building[1], [0.62, 0.68, 0.76], 0.5), 1.0),
        c3(mix3(th.building[2], [0.50, 0.55, 0.72], 0.55), 1.0),
        c3(mix3(th.accent, [0.85, 0.72, 0.45], 0.6), 1.0),
    ];
    let gold = c3(mix3(th.accent, [1.0, 0.8, 0.35], 0.5), 1.0);
    // main supertall cluster
    if let Some(site) = pick_site(track, &[0.42, 0.66, 0.24, 0.84], &[44.0, 36.0, 52.0], 46.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let ff = pseudo_frame(base);
        // Burj-style stepped needle
        let tiers: [(f32, f32, [f32; 3]); 6] = [
            (16.0, 28.0, [0.52, 0.64, 0.80]),
            (13.2, 34.0, [0.58, 0.70, 0.84]),
            (10.6, 38.0, [0.64, 0.76, 0.88]),
            (8.0, 34.0, [0.70, 0.80, 0.90]),
            (5.4, 24.0, [0.76, 0.84, 0.92]),
            (3.2, 16.0, [0.84, 0.90, 0.96]),
        ];
        let mut y = 0.0f32;
        for (r, h, col) in tiers {
            let c = c3(col, 1.0);
            tube(m, base + Vec3::Y * y, base + Vec3::Y * (y + h), r, r * 0.90, c, c, 12, GLASS_KIND, 0.0);
            y += h;
        }
        tube(m, base + Vec3::Y * y, base + Vec3::Y * (y + 30.0), 1.3, 0.16, c3([0.82, 0.88, 0.95], 1.0), gold, 8, 0.0, 0.0);
        m.box_at(base + Vec3::Y * (y + 30.3), Vec3::new(0.45, 0.45, 0.45), c3([1.0, 0.32, 0.25], 1.0), 1.0, false);
        // surrounding supertall towers
        for k in 0..7u32 {
            let ang = k as f32 / 7.0 * TAU_2 + 0.4;
            let rad = 22.0 + hash(k * 7 + 1) * 11.0;
            let dx = ang.cos() * rad;
            let dz = ang.sin() * rad;
            let w = 8.0 + hash(k * 5 + 2) * 5.5;
            let dep = 8.0 + hash(k * 11 + 3) * 5.0;
            let h = if k == 0 { 152.0 } else { 76.0 + hash(k * 13 + 4) * 72.0 };
            let col = glass_cols[(k as usize + 1) % glass_cols.len()];
            let mut f2 = ff;
            f2.pos = ff.pos + Vec3::new(dx, 0.0, dz);
            let d = if dx.abs() > 0.5 { -dx.signum() * hash(k * 3 + 5) * 4.0 } else { 0.0 };
            building(m, &f2, d, base.y, w, dep, h, col, k * 17 + 3, th);
            // crown + beacon on tall ones
            let top = f2.pos + Vec3::new(d, base.y + h, 0.0);
            if h > 100.0 {
                m.box_at(top + Vec3::Y * 3.0, Vec3::new(0.18, 3.0, 0.18), gold, 0.0, false);
                m.box_at(top + Vec3::Y * 6.2, Vec3::new(0.3, 0.3, 0.3), c3([1.0, 0.3, 0.22], 1.0), 1.0, false);
            }
        }
    }
    // satellite cluster further along the lap
    if let Some(site) = pick_site(track, &[0.70, 0.30, 0.86, 0.12], &[28.0, 36.0, 44.0], 26.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        for k in 0..4u32 {
            let ang = k as f32 / 4.0 * TAU_2 + 0.9;
            let rad = if k == 0 { 0.0 } else { 12.0 + hash(k * 7 + 2) * 7.0 };
            let f2 = pseudo_frame(base + Vec3::new(ang.cos() * rad, 0.0, ang.sin() * rad));
            let h = if k == 0 { 104.0 } else { 48.0 + hash(k * 9 + 4) * 46.0 };
            let w = 7.5 + hash(k * 5 + 1) * 4.0;
            let dep = 7.5 + hash(k * 3 + 6) * 4.0;
            let col = glass_cols[k as usize % glass_cols.len()];
            building(m, &f2, 0.0, base.y, w, dep, h, col, k * 23 + 7, th);
        }
    }
    // A8 fountain plaza
    if let Some(site) = pick_site(track, &[0.52, 0.34, 0.78, 0.16], &[20.0, 28.0, 34.0], 16.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        if !a8_prop(m, "a8_fountain", 15.597, base, 0.0, 11.0) {
            fountain_fallback(m, base, 11.0, th);
        }
    }
}

fn guiana_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    // Ariane-style rocket on a launch pad
    if let Some(site) = pick_site(track, &[0.36, 0.6, 0.2, 0.8], &[30.0, 38.0, 44.0], 34.0) {
        let b = Vec3::new(site.pos.x, site.ground, site.pos.z);
        m.box_at(b + Vec3::new(0.0, 0.8, 0.0), Vec3::new(11.0, 0.8, 11.0), c3([0.52, 0.53, 0.55], 1.0), 0.0, false);
        m.box_at(b + Vec3::Y * 1.65, Vec3::new(4.4, 0.08, 4.4), c3([0.08, 0.08, 0.1], 1.0), 0.0, false);
        let steel = c3([0.42, 0.45, 0.5], 1.0);
        let (gx, gz) = (-7.5f32, 2.5f32);
        for (ox, oz) in [(-1.3f32, -1.3f32), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
            let p0 = b + Vec3::new(gx + ox, 1.6, gz + oz);
            tube(m, p0, p0 + Vec3::Y * 34.0, 0.24, 0.18, steel, steel, 5, 0.0, 0.0);
        }
        for k in 0..7 {
            let c = b + Vec3::new(gx, 4.5 + k as f32 * 4.8, gz);
            m.box_at(c + Vec3::new(0.0, 0.0, 1.3), Vec3::new(1.45, 0.14, 0.14), steel, 0.0, false);
            m.box_at(c + Vec3::new(0.0, 0.0, -1.3), Vec3::new(1.45, 0.14, 0.14), steel, 0.0, false);
            m.box_at(c + Vec3::new(1.3, 0.0, 0.0), Vec3::new(0.14, 0.14, 1.45), steel, 0.0, false);
            m.box_at(c + Vec3::new(-1.3, 0.0, 0.0), Vec3::new(0.14, 0.14, 1.45), steel, 0.0, false);
        }
        m.box_at(b + Vec3::new(gx + 3.4, 24.0, gz - 1.2), Vec3::new(2.0, 0.35, 0.5), steel, 0.0, false);
        let white = c3([0.93, 0.94, 0.96], 1.0);
        let grey = c3([0.68, 0.70, 0.74], 1.0);
        let orange = c3([0.93, 0.48, 0.16], 1.0);
        let r0 = b + Vec3::new(0.0, 2.2, 0.0);
        tube(m, r0, r0 + Vec3::Y * 9.0, 1.5, 2.6, grey, white, 10, 0.0, 0.05);
        tube(m, r0 + Vec3::Y * 9.0, r0 + Vec3::Y * 36.0, 2.6, 2.6, white, white, 10, 0.0, 0.04);
        for (yy, cc) in [(13.0f32, grey), (18.0, c3([0.86, 0.87, 0.9], 1.0)), (23.0, grey)] {
            tube(m, r0 + Vec3::Y * yy, r0 + Vec3::Y * (yy + 0.9), 2.72, 2.72, cc, cc, 10, 0.0, 0.0);
        }
        tube(m, r0 + Vec3::Y * 36.0, r0 + Vec3::Y * 43.0, 2.9, 2.7, white, white, 10, 0.0, 0.08);
        cone(m, r0 + Vec3::Y * 43.0, 2.68, 7.0, white, 10);
        for sx in [-1.0f32, 1.0] {
            let bp = b + Vec3::new(sx * 3.4, 2.0, 0.0);
            tube(m, bp, bp + Vec3::Y * 26.0, 1.15, 1.15, white, white, 8, 0.0, 0.0);
            cone(m, bp + Vec3::Y * 26.0, 1.15, 4.2, orange, 8);
        }
        m.box_at(r0 + Vec3::Y * 50.2, Vec3::new(0.16, 0.16, 0.16), c3([1.0, 0.25, 0.2], 1.0), 1.0, false);
    }
    // Stone bastion fort
    if let Some(site) = pick_site(track, &[0.62, 0.24, 0.82, 0.44], &[26.0, 34.0, 42.0], 28.0) {
        let stone = c3(mix3([0.55, 0.53, 0.48], th.rock, 0.3), 1.0);
        let stone_d = c3([0.38, 0.37, 0.34], 1.0);
        let roof = c3([0.30, 0.18, 0.12], 1.0);
        let dark = c3([0.08, 0.07, 0.07], 1.0);
        let mut l = Mesh::new();
        for (cx, cz, hx, hz) in [(0.0f32, -11.0f32, 11.0f32, 1.3f32), (0.0, 11.0, 11.0, 1.3), (-11.0, 0.0, 1.3, 11.0), (11.0, 0.0, 1.3, 11.0)] {
            l.box_at(Vec3::new(cx, 3.6, cz), Vec3::new(hx, 3.6, hz), stone, 0.0, false);
        }
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            l.box_at(Vec3::new(sx * 11.5, 4.6, sz * 11.5), Vec3::new(3.0, 4.6, 3.0), stone_d, 0.0, false);
            l.box_at(Vec3::new(sx * 11.5, 9.6, sz * 11.5), Vec3::new(3.4, 0.5, 3.4), stone, 0.0, false);
            gable_roof(&mut l, sx * 11.5, sz * 11.5, 5.2, 5.2, 10.1, 1.9, roof, 0.0);
        }
        l.box_at(Vec3::new(0.0, 6.2, 0.0), Vec3::new(5.4, 6.2, 5.4), stone, 0.0, false);
        gable_roof(&mut l, 0.0, 0.0, 12.6, 12.6, 12.4, 3.4, roof, 0.0);
        l.box_at(Vec3::new(0.0, 18.5, 0.0), Vec3::new(0.1, 3.0, 0.1), c3([0.3, 0.3, 0.32], 1.0), 0.0, false);
        l.box_at(Vec3::new(1.1, 20.4, 0.0), Vec3::new(1.0, 0.55, 0.05), c3(th.accent, 1.0), 0.3, false);
        let sgn = if site.side > 0.0 { -1.0f32 } else { 1.0 };
        l.box_at(Vec3::new(sgn * 12.6, 4.4, 0.0), Vec3::new(1.5, 4.4, 3.2), stone_d, 0.0, false);
        l.box_at(Vec3::new(sgn * 13.2, 2.0, 0.0), Vec3::new(0.6, 2.0, 1.5), dark, 0.0, false);
        for k in -4..=4 {
            let x = k as f32 * 2.6;
            l.box_at(Vec3::new(x, 7.85, -11.0), Vec3::new(0.75, 0.65, 0.8), stone_d, 0.0, false);
            l.box_at(Vec3::new(x, 7.85, 11.0), Vec3::new(0.75, 0.65, 0.8), stone_d, 0.0, false);
            l.box_at(Vec3::new(-11.0, 7.85, x), Vec3::new(0.8, 0.65, 0.75), stone_d, 0.0, false);
            l.box_at(Vec3::new(11.0, 7.85, x), Vec3::new(0.8, 0.65, 0.75), stone_d, 0.0, false);
        }
        put_local(m, &l, &site.f, site.side * (track.half_width + site.extra), site.ground - site.f.pos.y);
    }
}

fn iceland_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let steam = [0.88, 0.94, 0.98, 1.0];
    let hot = c3([0.55, 0.92, 1.0], 1.0);
    for (i, &frac) in [0.14f32, 0.34, 0.55, 0.74, 0.90].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 24.0 + hash(i * 7 + 3) * 16.0;
        let p = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, p.x, p.z, 16.0) {
            continue;
        }
        let top = sea_y + 8.6;
        cliff(m, Vec3::new(p.x, sea_y, p.z), 13.0 + hash(i * 3 + 1) * 4.0, 9.4, i * 17 + 4, th, false);
        let gh = 1.4 + hash(i * 5 + 2) * 1.6;
        let gbase = Vec3::new(p.x, top - 0.3, p.z);
        tube(m, gbase, gbase + Vec3::Y * 2.0, 4.2, 1.1, c3(th.rock, 0.85), c3(mix3(th.rock_hi, [0.7, 0.78, 0.85], 0.4), 1.0), 10, ROCK_KIND, 0.0);
        tube(m, gbase + Vec3::Y * 2.0, gbase + Vec3::Y * 2.15, 0.95, 0.85, hot, hot, 10, 1.0, 0.0);
        let h1 = 7.0 + gh * 7.0 + if i == 1 { 12.0 } else { 0.0 };
        tube(m, gbase + Vec3::Y * 2.1, gbase + Vec3::Y * (2.1 + h1 * 0.55), 0.7, 1.6, c3([0.86, 0.95, 1.0], 1.0), steam, 8, 0.45, 0.25);
        blob(m, gbase + Vec3::Y * (2.1 + h1 * 0.72), 2.4 + gh, 2.2 + gh * 0.6, 2.4 + gh, i * 31 + 7, steam, [0.96, 0.98, 1.0, 1.0], 0.0, 0.45);
        blob(m, gbase + Vec3::Y * (2.1 + h1), 1.6 + gh * 0.5, 1.4 + gh * 0.4, 1.6 + gh * 0.5, i * 37 + 9, steam, [0.96, 0.98, 1.0, 1.0], 0.0, 0.4);
        for k in 0..5u32 {
            let ang = hash(i * 13 + k * 7 + 2) * TAU_2;
            let rad = 5.5 + hash(i * 17 + k * 5 + 1) * 5.0;
            let ib = Vec3::new(p.x + ang.cos() * rad, top - 0.4, p.z + ang.sin() * rad);
            let ih = 4.0 + hash(i * 19 + k * 3 + 4) * 9.0;
            let r = 1.0 + hash(i * 23 + k + 5) * 1.4;
            tube(m, ib, ib + Vec3::Y * ih, r, r * 0.18, c3([0.62, 0.84, 1.0], 1.0), c3([0.86, 0.96, 1.0], 1.0), 6, GLASS_KIND, 0.0);
        }
    }
}

fn london_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let half = track.half_width;
    // Big Ben clock tower
    if let Some(site) = pick_site(track, &[0.34, 0.58, 0.18, 0.82], &[26.0, 34.0, 42.0], 22.0) {
        let stone = c3(mix3([0.66, 0.58, 0.42], th.rock_hi, 0.25), 1.0);
        let stone_d = c3(mix3([0.50, 0.44, 0.33], th.rock, 0.2), 1.0);
        let roof = c3([0.16, 0.20, 0.24], 1.0);
        let gold = c3([0.95, 0.78, 0.32], 1.0);
        let face = c3([1.0, 0.96, 0.82], 1.0);
        let glass = c3([0.16, 0.18, 0.22], 1.0);
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 2.0, 0.0), Vec3::new(6.4, 2.0, 6.4), stone_d, 0.0, false);
        l.box_at(Vec3::new(0.0, 29.0, 0.0), Vec3::new(4.7, 27.0, 4.7), stone, 0.0, false);
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                l.box_at(Vec3::new(sx * 4.85, 29.0, sz * 4.85), Vec3::new(0.45, 27.0, 0.45), stone_d, 0.0, false);
            }
        }
        for y in [20.0f32, 38.0, 54.5] {
            l.box_at(Vec3::new(0.0, y, 0.0), Vec3::new(5.1, 0.35, 5.1), stone_d, 0.0, false);
        }
        for y in [10.0f32, 16.0, 26.0, 32.0, 44.0, 49.0] {
            for z in [-4.78f32, 4.78] {
                l.box_at(Vec3::new(0.0, y, z), Vec3::new(0.42, 2.1, 0.06), if y > 40.0 { face } else { glass }, if y > 40.0 { 0.35 } else { 0.0 }, false);
            }
            for x in [-4.78f32, 4.78] {
                l.box_at(Vec3::new(x, y, 0.0), Vec3::new(0.06, 2.1, 0.42), if y > 40.0 { face } else { glass }, if y > 40.0 { 0.35 } else { 0.0 }, false);
            }
        }
        // clock stage
        l.box_at(Vec3::new(0.0, 62.0, 0.0), Vec3::new(5.4, 6.0, 5.4), stone_d, 0.0, false);
        for sgn in [-1.0f32, 1.0] {
            l.box_at(Vec3::new(sgn * 5.5, 62.0, 0.0), Vec3::new(0.1, 3.1, 3.1), gold, 0.15, false);
            l.box_at(Vec3::new(sgn * 5.62, 62.0, 0.0), Vec3::new(0.08, 2.65, 2.65), face, 0.72, false);
            l.box_at(Vec3::new(sgn * 5.72, 62.4, 0.0), Vec3::new(0.04, 1.7, 0.14), glass, 0.0, false);
            l.box_at(Vec3::new(sgn * 5.72, 62.0, 0.9), Vec3::new(0.04, 0.14, 1.35), glass, 0.0, false);
            l.box_at(Vec3::new(0.0, 62.0, sgn * 5.5), Vec3::new(3.1, 3.1, 0.1), gold, 0.15, false);
            l.box_at(Vec3::new(0.0, 62.0, sgn * 5.62), Vec3::new(2.65, 2.65, 0.08), face, 0.72, false);
            l.box_at(Vec3::new(0.0, 62.4, sgn * 5.72), Vec3::new(0.14, 1.7, 0.04), glass, 0.0, false);
            l.box_at(Vec3::new(0.9, 62.0, sgn * 5.72), Vec3::new(1.35, 0.14, 0.04), glass, 0.0, false);
        }
        // belfry + spire
        l.box_at(Vec3::new(0.0, 73.0, 0.0), Vec3::new(4.4, 5.0, 4.4), stone, 0.0, false);
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                l.box_at(Vec3::new(sx * 4.4, 73.0, sz * 4.4), Vec3::new(0.5, 5.0, 0.5), stone_d, 0.0, false);
            }
        }
        for z in [-4.42f32, 4.42] {
            l.box_at(Vec3::new(0.0, 73.0, z), Vec3::new(1.3, 3.1, 0.06), glass, 0.0, false);
        }
        for x in [-4.42f32, 4.42] {
            l.box_at(Vec3::new(x, 73.0, 0.0), Vec3::new(0.06, 3.1, 1.3), glass, 0.0, false);
        }
        // spire: 4-sided pyramid (radius = half diagonal)
        cone(&mut l, Vec3::new(0.0, 78.0, 0.0), 6.2, 12.0, roof, 4);
        l.box_at(Vec3::new(0.0, 90.6, 0.0), Vec3::new(0.85, 0.85, 0.85), stone_d, 0.0, false);
        cone(&mut l, Vec3::new(0.0, 91.4, 0.0), 1.6, 5.2, roof, 4);
        blob(&mut l, Vec3::new(0.0, 97.2, 0.0), 0.5, 0.7, 0.5, 5, gold, c3([1.0, 0.9, 0.5], 1.0), 1.0, 0.1);
        put_local(m, &l, &site.f, site.side * (half + site.extra), site.ground - site.f.pos.y);
    }
    // London Eye observation wheel
    if let Some(site) = pick_site(track, &[0.62, 0.42, 0.78, 0.22], &[40.0, 32.0, 46.0], 42.0) {
        let b = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let fw = hfwd(&site.f);
        let r = hright(&site.f);
        let radial = r * site.side;
        let white = c3([0.88, 0.92, 0.96], 1.0);
        let steel = c3([0.62, 0.68, 0.74], 1.0);
        let cy = b + Vec3::Y * 57.0;
        let rad = 46.0f32;
        let seg = 36;
        for i in 0..seg {
            let a0 = i as f32 / seg as f32 * TAU_2;
            let a1 = (i + 1) as f32 / seg as f32 * TAU_2;
            let p0 = cy + (fw * a0.cos() + Vec3::Y * a0.sin()) * rad;
            let p1 = cy + (fw * a1.cos() + Vec3::Y * a1.sin()) * rad;
            tube(m, p0, p1, 0.55, 0.55, white, white, 6, 0.0, 0.0);
            let am = (a0 + a1) * 0.5;
            let dir = (fw * am.cos() + Vec3::Y * am.sin()).normalize();
            let cp = cy + dir * (rad + 1.8);
            tube(m, cp - r * 0.95, cp + r * 0.95, 1.15, 1.15, c3([0.94, 0.96, 1.0], 1.0), white, 8, GLASS_KIND, 0.0);
        }
        for i in 0..18 {
            let a = i as f32 / 18.0 * TAU_2;
            let p = cy + (fw * a.cos() + Vec3::Y * a.sin()) * rad;
            tube(m, cy, p, 0.16, 0.12, steel, steel, 4, 0.0, 0.0);
        }
        tube(m, cy - r * 0.95, cy + r * 0.95, 2.1, 2.1, steel, steel, 10, 0.0, 0.0);
        for sgn in [-1.0f32, 1.0] {
            let foot = b + fw * (sgn * 15.0) + radial * 6.0;
            tube(m, cy, foot, 1.05, 1.4, steel, steel, 6, 0.0, 0.0);
        }
        let back = b + radial * 22.0;
        tube(m, cy, back, 0.8, 1.2, steel, steel, 6, 0.0, 0.0);
        m.box_at(b + radial * 16.0, Vec3::new(6.0, 0.5, 6.0), c3([0.66, 0.68, 0.7], 1.0), 0.0, false);
    }
    // A8 street furniture: pillar boxes and Victorian streetlights along the verge
    for (i, &frac) in [0.16f32, 0.50, 0.88].iter().enumerate() {
        let s = track.length * frac;
        let f = track.frame(s);
        let side = outer_side(&f, -1.0);
        let extra = 3.0;
        let Some(gy) = shelf_ground(Look::City, &f, s, track.length, side, extra) else { continue };
        let base = Vec3::new(f.pos.x, gy, f.pos.z) + f.right * (side * (half + extra));
        let to_road = -f.right * side;
        let yaw = to_road.x.atan2(to_road.z) + 0.4 * (i as f32 - 1.0);
        if !a8_prop(m, "a8_mailbox", 1.806, base, yaw, 1.55) {
            mailbox_fallback(m, base, th);
        }
    }
    for (i, &frac) in [0.22f32, 0.46, 0.70, 0.92].iter().enumerate() {
        let s = track.length * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 3.2;
        let Some(gy) = shelf_ground(Look::City, &f, s, track.length, side, extra) else { continue };
        let base = Vec3::new(f.pos.x, gy, f.pos.z) + f.right * (side * (half + extra));
        let to_road = -f.right * side;
        let yaw = to_road.x.atan2(to_road.z);
        if !a8_prop(m, "a8_streetlight", 7.101, base, yaw, 6.6) {
            lamp(m, base, to_road, th);
        }
    }
}

fn monaco_tunnel_spans(len: f32) -> [(f32, f32); 3] {
    [(len * 0.11, len * 0.20), (len * 0.44, len * 0.53), (len * 0.76, len * 0.84)]
}

fn in_monaco_tunnel(len: f32, s: f32) -> bool {
    let s = s.rem_euclid(len);
    monaco_tunnel_spans(len).iter().any(|&(a, b)| s >= a - 2.0 && s <= b + 2.0)
}

fn monaco_tunnel_section(m: &mut Mesh, track: &Track, th: &Theme, s0: f32, s1: f32) {
    let half = track.half_width;
    let hw = half + 1.8;
    let h = 7.4f32;
    let wall_col = c3(mix3([0.56, 0.55, 0.58], th.rock, 0.25), 1.0);
    let roof_col = c3([0.26, 0.25, 0.28], 1.0);
    let concrete = c3([0.50, 0.49, 0.52], 1.0);
    let lamp = c3([1.0, 0.86, 0.62], 1.0);
    let n = ((s1 - s0) / 2.0).ceil() as u32;
    let step = (s1 - s0) / n as f32;
    for i in 0..n {
        let a = s0 + i as f32 * step;
        let b = a + step;
        let f0 = track.frame(a);
        let f1 = track.frame(b);
        let r0 = hright(&f0);
        let r1 = hright(&f1);
        let p = |f: &virazh_sim::Frame, r: Vec3, x: f32, y: f32| Vec3::new(f.pos.x + r.x * x, f.pos.y + y, f.pos.z + r.z * x);
        let l00 = p(&f0, r0, -hw, -0.2);
        let l01 = p(&f1, r1, -hw, -0.2);
        let l10 = p(&f0, r0, -hw, h);
        let l11 = p(&f1, r1, -hw, h);
        m.quad(l00, l01, l11, l10, r0, wall_col, ROCK_KIND, false);
        let r00 = p(&f0, r0, hw, -0.2);
        let r01 = p(&f1, r1, hw, -0.2);
        let r10 = p(&f0, r0, hw, h);
        let r11 = p(&f1, r1, hw, h);
        m.quad(r00, r10, r11, r01, -r0, wall_col, ROCK_KIND, false);
        let c00 = p(&f0, r0, -hw, h);
        let c01 = p(&f1, r1, -hw, h);
        let c10 = p(&f0, r0, hw, h);
        let c11 = p(&f1, r1, hw, h);
        m.quad(c00, c10, c11, c01, -Vec3::Y, roof_col, ROCK_KIND, false);
        let sw = 1.55f32;
        let sb0 = p(&f0, r0, -half, 0.14);
        let sb1 = p(&f1, r1, -half, 0.14);
        let sb2 = p(&f1, r1, -half - sw, 0.14);
        let sb3 = p(&f0, r0, -half - sw, 0.14);
        m.quad(sb0, sb3, sb2, sb1, Vec3::Y, concrete, 0.0, false);
        let sb4 = p(&f0, r0, half, 0.14);
        let sb5 = p(&f1, r1, half, 0.14);
        let sb6 = p(&f1, r1, half + sw, 0.14);
        let sb7 = p(&f0, r0, half + sw, 0.14);
        m.quad(sb4, sb5, sb6, sb7, Vec3::Y, concrete, 0.0, false);
        if ((a - s0) % 6.0) < step {
            for x in [-half * 0.45, half * 0.45] {
                let q0 = p(&f0, r0, x - 0.55, h - 0.12);
                let q1 = p(&f1, r1, x - 0.55, h - 0.12);
                let q2 = p(&f1, r1, x + 0.55, h - 0.12);
                let q3 = p(&f0, r0, x + 0.55, h - 0.12);
                m.quad(q0, q1, q2, q3, -Vec3::Y, lamp, 1.0, false);
            }
        }
    }
    let stone = c3([0.66, 0.62, 0.56], 1.0);
    let trim = c3(mix3([0.82, 0.72, 0.48], th.neon_a, 0.25), 1.0);
    let glow = c3([1.0, 0.85, 0.55], 1.0);
    for (s, dir) in [(s0, -1.0f32), (s1, 1.0)] {
        let f = track.frame(s);
        let mut l = Mesh::new();
        for sx in [-1.0f32, 1.0] {
            l.box_at(Vec3::new(sx * (hw + 0.9), 4.2, 0.0), Vec3::new(1.5, 4.6, 0.85), stone, 0.0, false);
            l.box_at(Vec3::new(sx * (hw + 0.9), 8.7, 0.0), Vec3::new(1.85, 0.42, 1.1), trim, 0.0, false);
        }
        l.box_at(Vec3::new(0.0, 8.15, 0.0), Vec3::new(hw + 2.4, 1.0, 0.9), stone, 0.0, false);
        l.box_at(Vec3::new(0.0, 9.5, 0.0), Vec3::new(hw + 2.8, 0.32, 1.1), trim, 0.0, false);
        l.box_at(Vec3::new(0.0, 9.95, 0.0), Vec3::new(1.3, 0.3, 0.55), glow, 1.0, false);
        let model = frame_mat(&f) * Mat4::from_translation(Vec3::new(0.0, 0.0, dir * 0.9));
        m.append(&l, &model, None);
    }
}

fn monaco_yachts(m: &mut Mesh, track: &Track) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let white = c3([0.94, 0.95, 0.97], 1.0);
    let glass = c3([0.16, 0.24, 0.34], 1.0);
    let wood = c3([0.46, 0.30, 0.17], 1.0);
    for i in 0..7u32 {
        let s = len * (0.08 + i as f32 * 0.125 + hash(i * 7 + 3) * 0.04);
        let f = track.frame(s);
        let extra = 18.0 + hash(i * 11 + 2) * 22.0;
        let d = half + extra;
        let mut l = Mesh::new();
        let big = 10.0 + hash(i * 5 + 1) * 9.0;
        let w = 2.6 + big * 0.08;
        let y0 = sea_y - f.pos.y;
        l.box_at(Vec3::new(0.0, y0 + 1.1, 0.0), Vec3::new(w, 1.5, big), white, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 2.65, 0.0), Vec3::new(w * 0.96, 0.22, big * 1.03), wood, 0.0, false);
        l.tri(Vec3::new(-w, y0 + 2.6, big), Vec3::new(w, y0 + 2.6, big), Vec3::new(0.0, y0 + 2.6, big + w * 1.8), Vec3::Y, white, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 3.6, -big * 0.18), Vec3::new(w * 0.72, 0.95, big * 0.48), white, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 3.7, -big * 0.18), Vec3::new(w * 0.74, 0.28, big * 0.42), glass, 0.2, false);
        l.box_at(Vec3::new(0.0, y0 + 4.9, -big * 0.26), Vec3::new(w * 0.48, 0.55, big * 0.3), white, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 5.0, -big * 0.26), Vec3::new(w * 0.5, 0.18, big * 0.22), glass, 0.2, false);
        l.box_at(Vec3::new(0.0, y0 + 7.4, -big * 0.34), Vec3::new(w * 0.42, 0.22, 0.22), white, 0.0, false);
        for sx in [-1.0f32, 1.0] {
            l.box_at(Vec3::new(sx * w * 0.38, y0 + 6.4, -big * 0.34), Vec3::new(0.16, 1.1, 0.22), white, 0.0, false);
        }
        l.box_at(Vec3::new(0.0, y0 + 9.2, -big * 0.34), Vec3::new(0.08, 1.9, 0.08), white, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 11.2, -big * 0.34), Vec3::new(0.14, 0.14, 0.14), c3([1.0, 0.35, 0.25], 1.0), 1.0, false);
        put_local(m, &l, &f, d, 0.0);
    }
}

fn monaco_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    for (s0, s1) in monaco_tunnel_spans(len) {
        monaco_tunnel_section(m, track, th, s0, s1);
    }
    monaco_yachts(m, track);
    // Prince's palace on the hill above the harbour
    if let Some(site) = pick_site(track, &[0.60, 0.30, 0.86, 0.44], &[34.0, 42.0, 28.0], 30.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let ff = pseudo_frame(base);
        let cream = c3(mix3([0.86, 0.78, 0.62], th.building[1], 0.2), 1.0);
        let roof = c3([0.30, 0.32, 0.36], 1.0);
        building(m, &ff, 0.0, base.y, 32.0, 13.0, 17.0, cream, 3, th);
        for sx in [-1.0f32, 1.0] {
            building(m, &ff, sx * 14.5, base.y, 7.5, 15.0, 22.0, c3(mix3([0.86, 0.78, 0.62], th.building[2], 0.15), 1.0), 5 + sx as u32, th);
            cone(m, Vec3::new(base.x + sx * 14.5, base.y + 22.0, base.z), 6.2, 5.6, roof, 4);
        }
        // colonnade on both long facades
        let col = c3([0.92, 0.88, 0.80], 1.0);
        for sz in [-1.0f32, 1.0] {
            for k in -7..=7 {
                let x = k as f32 * 2.1;
                let p0 = Vec3::new(base.x + x, base.y, base.z + sz * 7.1);
                tube(m, p0, p0 + Vec3::Y * 11.5, 0.42, 0.38, col, col, 6, 0.0, 0.0);
            }
            let e = base + Vec3::new(0.0, 12.0, sz * 7.1);
            m.box_at(e, Vec3::new(15.6, 0.55, 0.75), col, 0.0, false);
        }
    }
}

fn nevada_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    let half = track.half_width;
    let neon_a = c3(th.neon_a, 1.0);
    let neon_b = c3(th.neon_b, 1.0);
    let dark = c3([0.10, 0.09, 0.12], 1.0);
    let bulb = c3([1.0, 0.85, 0.4], 1.0);
    let count = ((len - 120.0) / 120.0).floor().max(1.0) as u32;
    for i in 0..count {
        let s = 75.0 + i as f32 * 120.0;
        let f = track.frame(s);
        if shelf_cap(f.curvature, -1.0) < 2.4 || shelf_cap(f.curvature, 1.0) < 2.4 {
            continue;
        }
        let gh = f.pos.y;
        let col = if i % 2 == 0 { neon_a } else { neon_b };
        for side in [-1.0f32, 1.0] {
            road_box(m, &f, side * (half + 1.55), gh + 4.9, Vec3::new(0.32, 4.9, 0.32), dark, 0.0);
            road_box(m, &f, side * (half + 1.55), gh + 2.4, Vec3::new(0.42, 0.18, 0.42), col, 0.8);
        }
        road_box(m, &f, 0.0, gh + 9.95, Vec3::new(half + 2.4, 0.5, 0.5), dark, 0.0);
        road_box(m, &f, 0.0, gh + 9.42, Vec3::new(half + 1.95, 0.12, 0.6), col, 1.0);
        road_box(m, &f, 0.0, gh + 10.55, Vec3::new(1.5, 0.62, 0.65), col, 0.9);
        for k in 0..6 {
            let x = (k as f32 - 2.5) * (half + 1.2) / 3.0;
            road_box(m, &f, x, gh + 10.55, Vec3::new(0.22, 0.22, 0.72), bulb, 1.0);
        }
    }
    // roadside star signs
    for (k, &frac) in [0.28f32, 0.68].iter().enumerate() {
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if k == 0 { 1.0 } else { -1.0 });
        let extra = 8.0;
        if extra > shelf_cap(f.curvature, side) - 1.0 {
            continue;
        }
        let gy = f.pos.y + shelf_height(Look::Desert, extra, s, len);
        let d = side * (half + extra);
        let r = hright(&f);
        let fw = hfwd(&f);
        let c = Vec3::new(f.pos.x, gy, f.pos.z) + r * d;
        let base_rel = gy - f.pos.y;
        // posts
        for sx in [-1.6f32, 1.6] {
            let p0 = c + fw * sx;
            tube(m, p0, p0 + Vec3::Y * 9.0, 0.2, 0.2, dark, dark, 5, 0.0, 0.0);
        }
        // slab + neon frame
        road_box(m, &f, d, base_rel + 9.4, Vec3::new(0.28, 2.9, 4.6), dark, 0.0);
        road_box(m, &f, d, base_rel + 12.25, Vec3::new(0.32, 0.16, 4.7), neon_b, 1.0);
        road_box(m, &f, d, base_rel + 6.55, Vec3::new(0.32, 0.16, 4.7), neon_b, 1.0);
        for sz in [-1.0f32, 1.0] {
            let p = c + fw * (sz * 4.62);
            tube(m, p + Vec3::Y * 6.6, p + Vec3::Y * 12.2, 0.14, 0.14, neon_a, neon_a, 5, 0.0, 0.0);
        }
        // 7-point star on both faces
        let toward = -r * side;
        for face in [1.0f32, -1.0] {
            let sc = c + Vec3::Y * 10.6 + toward * (face * 0.42);
            for i in 0..14 {
                let a0 = i as f32 / 14.0 * TAU_2 + std::f32::consts::FRAC_PI_2;
                let a1 = (i + 1) as f32 / 14.0 * TAU_2 + std::f32::consts::FRAC_PI_2;
                let r0 = if i % 2 == 0 { 3.4 } else { 1.45 };
                let r1 = if (i + 1) % 2 == 0 { 3.4 } else { 1.45 };
                let p0 = sc + fw * (a0.cos() * r0) + Vec3::Y * (a0.sin() * r0);
                let p1 = sc + fw * (a1.cos() * r1) + Vec3::Y * (a1.sin() * r1);
                m.tri(sc, p0, p1, toward * face, bulb, 1.0, false);
            }
        }
    }
}

fn san_diego_carrier(m: &mut Mesh, track: &Track) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let mut picked = None;
    for frac in [0.40f32, 0.62, 0.22, 0.80] {
        let s = len * frac;
        let f = track.frame(s);
        let p = f.pos + f.right * (half + 40.0);
        let ok = [-52.0f32, -26.0, 26.0, 52.0].iter().all(|&t| {
            let q = p + f.tangent * t;
            clear_of_track(track, q.x, q.z, 19.0)
        });
        if ok {
            picked = Some((s, f, p));
            break;
        }
    }
    let Some((_s, f, p)) = picked else { return };
    let _ = p;
    let hull = c3([0.42, 0.44, 0.47], 1.0);
    let deck = c3([0.30, 0.31, 0.34], 1.0);
    let island = c3([0.48, 0.50, 0.53], 1.0);
    let dark = c3([0.10, 0.12, 0.16], 1.0);
    let line = c3([0.86, 0.86, 0.82], 1.0);
    let jet = c3([0.72, 0.75, 0.80], 1.0);
    let mut l = Mesh::new();
    // hull + flight deck
    l.box_at(Vec3::new(0.0, 0.8, 0.0), Vec3::new(10.5, 6.8, 58.0), hull, 0.0, false);
    l.box_at(Vec3::new(0.0, 7.75, 0.0), Vec3::new(13.5, 0.55, 64.0), deck, 0.0, false);
    // angled landing deck
    let mut ang = Mesh::new();
    ang.box_at(Vec3::ZERO, Vec3::new(5.2, 0.3, 42.0), deck, 0.0, false);
    let am = Mat4::from_translation(Vec3::new(7.5, 7.9, -6.0)) * Mat4::from_rotation_y(-0.13);
    l.append(&ang, &am, None);
    // runway stripes
    l.box_at(Vec3::new(-2.0, 8.33, 2.0), Vec3::new(0.16, 0.03, 46.0), line, 0.25, false);
    l.box_at(Vec3::new(2.0, 8.33, 2.0), Vec3::new(0.16, 0.03, 46.0), line, 0.25, false);
    for k in 0..9 {
        l.box_at(Vec3::new(0.0, 8.33, -34.0 + k as f32 * 8.0), Vec3::new(0.18, 0.03, 1.8), line, 0.25, false);
    }
    // island superstructure
    l.box_at(Vec3::new(5.0, 13.2, 8.0), Vec3::new(3.2, 5.2, 5.5), island, 0.0, false);
    l.box_at(Vec3::new(5.0, 16.4, 8.0), Vec3::new(3.35, 0.55, 5.6), dark, 0.2, false);
    l.box_at(Vec3::new(5.0, 19.0, 8.0), Vec3::new(2.2, 1.5, 2.6), island, 0.0, false);
    // mast (world-space vertical inside local mesh = local Y, fine)
    l.box_at(Vec3::new(5.0, 24.5, 8.0), Vec3::new(0.3, 4.0, 0.3), island, 0.0, false);
    l.box_at(Vec3::new(5.0, 26.0, 8.0), Vec3::new(2.6, 0.16, 0.16), island, 0.0, false);
    l.box_at(Vec3::new(5.0, 29.0, 8.0), Vec3::new(0.24, 0.24, 0.24), c3([1.0, 0.35, 0.25], 1.0), 1.0, false);
    // parked aircraft silhouettes
    for k in 0..6u32 {
        let x = -6.5 + (k % 2) as f32 * 3.2 + hash(k * 7 + 2) * 1.2;
        let z = -38.0 + k as f32 * 11.5 + hash(k * 5 + 1) * 2.0;
        let yaw = if k % 2 == 0 { 0.45f32 } else { -0.45 };
        let mut a = Mesh::new();
        a.box_at(Vec3::new(0.0, 0.35, 0.0), Vec3::new(0.5, 0.35, 2.6), jet, 0.0, false);
        a.box_at(Vec3::new(0.0, 0.42, 0.5), Vec3::new(2.4, 0.08, 0.95), jet, 0.0, false);
        a.box_at(Vec3::new(0.0, 0.85, -1.8), Vec3::new(0.07, 0.55, 0.65), jet, 0.0, false);
        a.box_at(Vec3::new(0.0, 0.62, 2.2), Vec3::new(0.1, 0.32, 0.5), dark, 0.0, false);
        let am2 = Mat4::from_translation(Vec3::new(x, 8.35, z)) * Mat4::from_rotation_y(yaw);
        l.append(&a, &am2, None);
    }
    put_local(m, &l, &f, half + 40.0, sea_y - f.pos.y);
}

fn san_diego_bridge(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    let mut chosen = None;
    for frac in [0.66f32, 0.50, 0.78, 0.30] {
        let s = len * frac;
        let f = track.frame(s);
        let ok = [-82.0f32, -56.0, -30.0, 30.0, 56.0, 82.0].iter().all(|&x| {
            let p = f.pos + f.right * x;
            clear_of_track(track, p.x, p.z, 10.0)
        });
        if ok {
            chosen = Some(f);
            break;
        }
    }
    let Some(f) = chosen else { return };
    let steel = c3([0.50, 0.56, 0.64], 1.0);
    let deck_c = c3([0.34, 0.42, 0.52], 1.0);
    let asphalt = c3([0.11, 0.11, 0.13], 1.0);
    let light = c3([0.74, 0.78, 0.82], 1.0);
    let line = c3([0.92, 0.88, 0.72], 1.0);
    let mut l = Mesh::new();
    let deck_y = 14.5f32;
    l.box_at(Vec3::new(0.0, deck_y, 0.0), Vec3::new(86.0, 0.55, 7.2), deck_c, 0.0, false);
    l.box_at(Vec3::new(0.0, deck_y + 0.62, 0.0), Vec3::new(86.0, 0.08, 5.8), asphalt, 0.0, false);
    for sz in [-1.0f32, 1.0] {
        l.box_at(Vec3::new(0.0, deck_y + 1.0, sz * 7.0), Vec3::new(86.0, 0.35, 0.2), light, 0.0, false);
    }
    for k in 0..21 {
        let x = -80.0 + k as f32 * 8.0;
        l.box_at(Vec3::new(x, deck_y + 0.72, 0.0), Vec3::new(1.8, 0.04, 0.16), line, 0.3, false);
    }
    // pylons and stay cables
    for sx in [-1.0f32, 1.0] {
        let tx = sx * 32.0;
        l.box_at(Vec3::new(tx, 14.0, 0.0), Vec3::new(2.2, 27.0, 2.4), steel, 0.0, false);
        l.box_at(Vec3::new(tx, 41.2, 0.0), Vec3::new(2.8, 0.7, 3.0), light, 0.0, false);
        l.box_at(Vec3::new(tx, 24.0, 0.0), Vec3::new(2.5, 0.5, 2.7), steel, 0.0, false);
    }
    // cables drawn in world space through local frame (local coords -> put_local transforms)
    // Instead of tubes in local space, build world cables directly after put_local below.
    put_local(m, &l, &f, 0.0, 0.0);
    let base = f.pos;
    let r = hright(&f);
    let fw = hfwd(&f);
    let cab = c3([0.86, 0.90, 0.94], 1.0);
    for sx in [-1.0f32, 1.0] {
        let tx = sx * 32.0;
        let top = base + r * tx + Vec3::Y * 40.5;
        for dir in [-1.0f32, 1.0] {
            for k in 1..=5 {
                let dx = dir * k as f32 * 11.0;
                let anchor_x = tx + dx;
                if anchor_x.abs() > 84.0 || (anchor_x * sx) < 8.0 && k > 1 {
                    continue;
                }
                for sz in [-1.0f32, 1.0] {
                    let a = top + fw * (sz * 1.2) + Vec3::Y * -1.2;
                    let b = base + r * anchor_x + fw * (sz * 4.6) + Vec3::Y * (deck_y + 1.0);
                    tube(m, a, b, 0.14, 0.1, cab, cab, 4, 0.0, 0.0);
                }
            }
        }
    }
    let _ = th;
}

fn venice_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    // St Mark's Campanile + Doge's palace
    if let Some(site) = pick_site(track, &[0.40, 0.62, 0.22, 0.82], &[24.0, 32.0, 40.0], 26.0) {
        let brick = c3(mix3([0.68, 0.35, 0.24], th.rock_hi, 0.15), 1.0);
        let brick_d = c3([0.50, 0.26, 0.18], 1.0);
        let white = c3([0.90, 0.88, 0.82], 1.0);
        let green = c3([0.24, 0.52, 0.42], 1.0);
        let gold = c3([1.0, 0.82, 0.32], 1.0);
        let dark = c3([0.12, 0.10, 0.10], 1.0);
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 1.4, 0.0), Vec3::new(4.8, 1.4, 4.8), white, 0.0, false);
        l.box_at(Vec3::new(0.0, 29.0, 0.0), Vec3::new(3.6, 26.2, 3.6), brick, 0.0, false);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2;
            let (nx, nz) = (a.cos(), a.sin());
            for off in [-2.4f32, 0.0, 2.4] {
                let px = nx * 3.62 - nz * off;
                let pz = nz * 3.62 + nx * off;
                let half = if nx.abs() > 0.5 { Vec3::new(0.14, 26.2, 0.22) } else { Vec3::new(0.22, 26.2, 0.14) };
                l.box_at(Vec3::new(px, 29.0, pz), half, brick_d, 0.0, false);
            }
            for yy in [10.0f32, 20.0, 30.0, 40.0, 50.0] {
                let px = nx * 3.66;
                let pz = nz * 3.66;
                let half = if nx.abs() > 0.5 { Vec3::new(0.06, 1.25, 0.42) } else { Vec3::new(0.42, 1.25, 0.06) };
                l.box_at(Vec3::new(px, yy, pz), half, dark, 0.0, false);
            }
        }
        l.box_at(Vec3::new(0.0, 55.4, 0.0), Vec3::new(4.2, 0.45, 4.2), white, 0.0, false);
        l.box_at(Vec3::new(0.0, 59.6, 0.0), Vec3::new(3.9, 3.8, 3.9), white, 0.0, false);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2;
            let (nx, nz) = (a.cos(), a.sin());
            let half = if nx.abs() > 0.5 { Vec3::new(0.08, 2.5, 1.25) } else { Vec3::new(1.25, 2.5, 0.08) };
            l.box_at(Vec3::new(nx * 3.95, 59.6, nz * 3.95), half, dark, 0.0, false);
        }
        l.box_at(Vec3::new(0.0, 63.8, 0.0), Vec3::new(4.5, 0.5, 4.5), white, 0.0, false);
        l.box_at(Vec3::new(0.0, 65.2, 0.0), Vec3::new(3.1, 0.9, 3.1), brick_d, 0.0, false);
        cone(&mut l, Vec3::new(0.0, 66.1, 0.0), 4.2, 13.0, green, 4);
        blob(&mut l, Vec3::new(0.0, 80.2, 0.0), 0.7, 0.9, 0.7, 3, gold, c3([1.0, 0.92, 0.55], 1.0), 1.0, 0.1);
        let d_camp = site.side * (half + site.extra);
        put_local(m, &l, &site.f, d_camp, site.ground - site.f.pos.y);
        // Doge's palace: pale-pink arcaded block along the road beside the campanile
        let p_shift = site.f.pos + hfwd(&site.f) * 22.0;
        let ind = shelf_ground(Look::Harbor, &track.frame(site.s + 22.0), site.s + 22.0, len, site.side, site.extra).unwrap_or(site.ground);
        let ff = pseudo_frame(p_shift);
        let pink = c3([0.86, 0.72, 0.62], 1.0);
        building(m, &ff, 0.0, ind, 12.0, 26.0, 16.0, pink, 7, th);
        let white = c3([0.93, 0.90, 0.84], 1.0);
        let toward = -site.side;
        for k in 0..14 {
            let z = -12.0 + k as f32 * 1.85;
            let p0 = Vec3::new(ff.pos.x, ind, ff.pos.z + z) + Vec3::X * (toward * 6.2);
            tube(m, p0, p0 + Vec3::Y * 5.6, 0.3, 0.28, white, white, 6, 0.0, 0.0);
            let p1 = Vec3::new(ff.pos.x, ind + 9.5, ff.pos.z + z) + Vec3::X * (toward * 6.2);
            tube(m, p1, p1 + Vec3::Y * 4.2, 0.28, 0.26, white, white, 6, 0.0, 0.0);
        }
        for (yy, hh) in [(6.1f32, 0.45f32), (14.0, 0.45)] {
            m.box_at(Vec3::new(ff.pos.x + toward * 6.2, ind + yy, ff.pos.z), Vec3::new(0.55, hh, 12.6), white, 0.0, false);
        }
    }
    // gondolas + painted mooring poles on the canal (right side)
    let black_h = c3([0.05, 0.05, 0.06], 1.0);
    let gold = c3([0.92, 0.75, 0.32], 1.0);
    let red = c3([0.72, 0.14, 0.12], 1.0);
    let white = c3([0.92, 0.92, 0.9], 1.0);
    let blue = c3([0.16, 0.35, 0.62], 1.0);
    for i in 0..12u32 {
        let s = len * (0.04 + i as f32 / 12.0 + hash(i * 7 + 5) * 0.02);
        let f = track.frame(s);
        let extra = 11.0 + hash(i * 11 + 2) * 16.0;
        let d = half + extra;
        let mut l = Mesh::new();
        let y0 = sea_y - f.pos.y;
        l.box_at(Vec3::new(0.0, y0 + 0.55, 0.0), Vec3::new(0.62, 0.42, 4.2), black_h, 0.0, false);
        l.tri(Vec3::new(-0.62, y0 + 0.97, 4.2), Vec3::new(0.62, y0 + 0.97, 4.2), Vec3::new(0.0, y0 + 1.45, 5.5), Vec3::Y, black_h, 0.0, false);
        l.tri(Vec3::new(-0.62, y0 + 0.97, -4.2), Vec3::new(0.62, y0 + 0.97, -4.2), Vec3::new(0.0, y0 + 1.25, -5.0), Vec3::Y, black_h, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 1.9, 5.45), Vec3::new(0.08, 0.9, 0.12), gold, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 2.35, 5.85), Vec3::new(0.08, 0.5, 0.32), gold, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 1.12, -0.9), Vec3::new(0.46, 0.18, 0.8), red, 0.0, false);
        l.box_at(Vec3::new(0.0, y0 + 1.1, 1.1), Vec3::new(0.40, 0.15, 0.6), gold, 0.0, false);
        l.box_at(Vec3::new(0.95, y0 + 1.5, -1.6), Vec3::new(0.05, 0.05, 1.5), white, 0.0, false);
        l.box_at(Vec3::new(1.05, y0 + 1.15, -2.9), Vec3::new(0.28, 0.08, 0.65), gold, 0.0, false);
        l.box_at(Vec3::new(0.42, y0 + 1.45, -0.4), Vec3::new(0.12, 0.55, 0.16), blue, 0.0, false);
        l.box_at(Vec3::new(0.42, y0 + 2.1, -0.4), Vec3::new(0.18, 0.16, 0.3), c3([0.93, 0.82, 0.7], 1.0), 0.0, false);
        put_local(m, &l, &f, d, 0.0);
        for k in 0..3 {
            let px = (k as f32 - 1.0) * 1.7 + 1.8;
            let pz = -5.5 + hash(i * 13 + k * 5 + 1) * 11.0;
            let col = if (i + k) % 2 == 0 { red } else { blue };
            let q = f.pos + hright(&f) * (d + px) + hfwd(&f) * pz;
            let base = Vec3::new(q.x, sea_y, q.z);
            tube(m, base, base + Vec3::Y * 4.2, 0.16, 0.16, white, white, 5, 0.0, 0.0);
            tube(m, base + Vec3::Y * 2.8, base + Vec3::Y * 4.2, 0.19, 0.19, col, col, 5, 0.0, 0.0);
        }
    }
    // Rialto-style stone arch bridge spanning the road
    let stone = c3([0.78, 0.74, 0.66], 1.0);
    let stone_d = c3([0.62, 0.58, 0.52], 1.0);
    let roof = c3([0.36, 0.30, 0.26], 1.0);
    for frac in [0.50f32, 0.28, 0.74] {
        let s = len * frac;
        let f = track.frame(s);
        if !clear_elsewhere(track, s, f.pos.x, f.pos.z, 16.0) {
            continue;
        }
        let w = half + 9.0;
        let base_y = 2.0f32;
        let apex_y = 8.8f32;
        let mut l = Mesh::new();
        for sx in [-1.0f32, 1.0] {
            l.box_at(Vec3::new(sx * (w - 2.0), 4.2, 0.0), Vec3::new(2.4, 5.2, 5.0), stone_d, 0.0, false);
        }
        let n = 8;
        for k in 0..n {
            let ang0 = std::f32::consts::PI * k as f32 / n as f32;
            let ang1 = std::f32::consts::PI * (k + 1) as f32 / n as f32;
            let x0 = -w * ang0.cos();
            let x1 = -w * ang1.cos();
            let y0 = base_y + (apex_y - base_y) * ang0.sin();
            let y1 = base_y + (apex_y - base_y) * ang1.sin();
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let seg_len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
            let ang = (y1 - y0).atan2(x1 - x0);
            let mut band = Mesh::new();
            band.box_at(Vec3::ZERO, Vec3::new(seg_len * 0.54, 0.55, 5.0), stone, 0.0, false);
            let mat = Mat4::from_translation(Vec3::new(cx, cy + 0.55, 0.0)) * Mat4::from_rotation_z(ang);
            l.append(&band, &mat, None);
            for sz in [-1.0f32, 1.0] {
                let mut par = Mesh::new();
                par.box_at(Vec3::ZERO, Vec3::new(seg_len * 0.54, 0.45, 0.22), stone_d, 0.0, false);
                let pm = Mat4::from_translation(Vec3::new(cx, cy + 1.75, sz * 4.9)) * Mat4::from_rotation_z(ang);
                l.append(&par, &pm, None);
                let mut post = Mesh::new();
                post.box_at(Vec3::ZERO, Vec3::new(0.14, 0.55, 0.3), stone, 0.0, false);
                let pp = Mat4::from_translation(Vec3::new(cx, cy + 2.45, sz * 4.9)) * Mat4::from_rotation_z(ang);
                l.append(&post, &pp, None);
            }
        }
        // central portico on the crown of the bridge
        l.box_at(Vec3::new(0.0, apex_y + 1.15, 0.0), Vec3::new(3.6, 0.35, 4.6), stone_d, 0.0, false);
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                l.box_at(Vec3::new(sx * 2.6, apex_y + 3.3, sz * 3.4), Vec3::new(0.34, 2.2, 0.34), stone, 0.0, false);
            }
        }
        l.box_at(Vec3::new(0.0, apex_y + 5.6, 0.0), Vec3::new(3.6, 0.35, 4.3), stone, 0.0, false);
        gable_roof(&mut l, 0.0, 0.0, 7.6, 9.4, apex_y + 5.95, 2.1, roof, 0.0);
        put_local(m, &l, &f, 0.0, 0.0);
        break;
    }
}

fn tokyo_torii(m: &mut Mesh, f: &virazh_sim::Frame, d: f32, base_y: f32, span: f32, h: f32) {
    let red = c3([0.88, 0.17, 0.09], 1.0);
    let black = c3([0.08, 0.08, 0.10], 1.0);
    let t = (span * 0.16).clamp(0.38, 0.78);
    let mut l = Mesh::new();
    for sx in [-1.0f32, 1.0] {
        l.box_at(Vec3::new(sx * span, h * 0.5, 0.0), Vec3::new(t, h * 0.5, t), red, 0.0, false);
        l.box_at(Vec3::new(sx * span, 0.35, 0.0), Vec3::new(t * 1.35, 0.35, t * 1.35), black, 0.0, false);
    }
    l.box_at(Vec3::new(0.0, h * 0.72, 0.0), Vec3::new(span + t * 1.7, t * 0.7, t * 0.75), red, 0.0, false);
    l.box_at(Vec3::new(0.0, h + t * 0.7, 0.0), Vec3::new(span + t * 3.0, t * 0.75, t * 1.05), red, 0.0, false);
    l.box_at(Vec3::new(0.0, h + t * 1.65, 0.0), Vec3::new(span + t * 3.4, t * 0.5, t * 1.3), black, 0.0, false);
    for sx in [-1.0f32, 1.0] {
        l.box_at(Vec3::new(sx * (span + t * 2.9), h + t * 2.15, 0.0), Vec3::new(t * 1.1, t * 0.42, t * 1.3), black, 0.0, false);
    }
    l.box_at(Vec3::new(0.0, h * 0.88, 0.0), Vec3::new(t * 1.15, t * 1.45, t * 0.45), black, 0.0, false);
    l.box_at(Vec3::new(0.0, h * 0.88, 0.0), Vec3::new(t * 0.7, t * 0.95, t * 0.5), c3([0.86, 0.72, 0.36], 1.0), 0.15, false);
    put_local(m, &l, f, d, base_y);
}

fn tokyo_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    let half = track.half_width;
    // Tokyo Tower
    if let Some(site) = pick_site(track, &[0.45, 0.68, 0.24, 0.84], &[38.0, 46.0, 30.0], 34.0) {
        let b = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let orange = c3([0.95, 0.34, 0.12], 1.0);
        let white = c3([0.92, 0.92, 0.90], 1.0);
        let deck_c = c3([0.88, 0.88, 0.86], 1.0);
        let glass = c3([0.16, 0.22, 0.30], 1.0);
        let corners = |y: f32, r: f32| [Vec3::new(r, y, r), Vec3::new(-r, y, r), Vec3::new(-r, y, -r), Vec3::new(r, y, -r)];
        let lower = [(0.0f32, 20.0f32, 13.0f32, 10.0f32), (20.0, 42.0, 10.0, 6.4), (42.0, 62.0, 6.4, 3.3)];
        for (si, &(y0, y1, r0, r1)) in lower.iter().enumerate() {
            let a = corners(y0, r0);
            let c = corners(y1, r1);
            let col = if si % 2 == 0 { orange } else { white };
            let alt = if si % 2 == 0 { white } else { orange };
            for k in 0..4 {
                let k2 = (k + 1) % 4;
                tube(m, b + a[k], b + c[k], 1.25, 0.95, orange, white, 6, 0.0, 0.0);
                tube(m, b + c[k], b + c[k2], 0.6, 0.6, alt, alt, 5, 0.0, 0.0);
                tube(m, b + a[k], b + a[k2], 0.55, 0.55, col, col, 5, 0.0, 0.0);
                tube(m, b + a[k], b + c[k2], 0.3, 0.3, white, white, 4, 0.0, 0.0);
                tube(m, b + a[k2], b + c[k], 0.3, 0.3, orange, orange, 4, 0.0, 0.0);
            }
        }
        // main observatory
        m.box_at(b + Vec3::Y * 44.0, Vec3::new(9.8, 3.6, 9.8), deck_c, 0.0, false);
        m.box_at(b + Vec3::Y * 44.0, Vec3::new(9.95, 1.1, 9.95), glass, 0.25, false);
        m.box_at(b + Vec3::Y * 40.8, Vec3::new(10.4, 0.45, 10.4), orange, 0.0, false);
        m.box_at(b + Vec3::Y * 47.2, Vec3::new(10.4, 0.45, 10.4), orange, 0.0, false);
        let upper = [(62.0f32, 78.0f32, 3.3f32, 2.3f32), (78.0, 94.0, 2.3, 1.35)];
        for (si, &(y0, y1, r0, r1)) in upper.iter().enumerate() {
            let a = corners(y0, r0);
            let c = corners(y1, r1);
            let col = if si % 2 == 0 { white } else { orange };
            for k in 0..4 {
                let k2 = (k + 1) % 4;
                tube(m, b + a[k], b + c[k], 0.78, 0.55, col, col, 5, 0.0, 0.0);
                tube(m, b + c[k], b + c[k2], 0.42, 0.42, orange, orange, 4, 0.0, 0.0);
                tube(m, b + a[k], b + c[k2], 0.22, 0.22, white, white, 4, 0.0, 0.0);
            }
        }
        m.box_at(b + Vec3::Y * 76.0, Vec3::new(5.6, 2.4, 5.6), deck_c, 0.0, false);
        m.box_at(b + Vec3::Y * 76.0, Vec3::new(5.75, 0.8, 5.75), glass, 0.25, false);
        m.box_at(b + Vec3::Y * 73.4, Vec3::new(6.0, 0.35, 6.0), white, 0.0, false);
        for (k, &(y0, y1, col)) in [(94.0f32, 104.0f32, orange), (104.0, 114.0, white), (114.0, 124.0, orange)].iter().enumerate() {
            let r0 = 1.05 - k as f32 * 0.18;
            tube(m, b + Vec3::Y * y0, b + Vec3::Y * y1, r0, r0 - 0.16, col, col, 8, 0.0, 0.0);
        }
        m.box_at(b + Vec3::Y * 125.0, Vec3::new(0.35, 0.35, 0.35), c3([1.0, 0.18, 0.12], 1.0), 1.0, false);
    }
    // vermilion torii gates: two spanning the road, several along the verges
    for (i, &frac) in [0.30f32, 0.72].iter().enumerate() {
        let s = len * frac;
        let f = track.frame(s);
        if shelf_cap(f.curvature, -1.0) < 2.6 || shelf_cap(f.curvature, 1.0) < 2.6 {
            continue;
        }
        let span = half + 2.4 + if i == 1 { 0.6 } else { 0.0 };
        tokyo_torii(m, &f, 0.0, 0.0, span, 8.8);
    }
    for (i, &frac) in [0.18f32, 0.42, 0.60, 0.86].iter().enumerate() {
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 5.6;
        let Some(gy) = shelf_ground(Look::City, &f, s, len, side, extra) else { continue };
        // rotate so the gate faces the road (beams along the tangent)
        let f_face = virazh_sim::Frame {
            pos: f.pos,
            tangent: f.right,
            right: f.tangent,
            up: f.up,
            bank: 0.0,
            curvature: 0.0,
        };
        tokyo_torii(m, &f_face, side * (half + extra), gy - f.pos.y, 2.35, 6.4);
    }
    // A8 skyline landmarks: Skytree, Cocoon, Government, Roppongi Hills, Shinjuku Park Tower
    let towers: [(&str, f32, f32, &[f32], &[f32], u32); 5] = [
        ("a8_skytree", 661.76, 188.0, &[0.56, 0.38, 0.76, 0.20], &[56.0, 48.0, 52.0], 3),
        ("a8_cocoon", 392.519, 126.0, &[0.30, 0.62, 0.88, 0.10], &[44.0, 50.0, 40.0], 7),
        ("a8_goverment", 267.477, 102.0, &[0.48, 0.70, 0.16, 0.90], &[42.0, 50.0, 38.0], 11),
        ("a8_roppongi", 251.901, 110.0, &[0.64, 0.34, 0.82, 0.06], &[40.0, 48.0, 36.0], 13),
        ("a8_shinjuku", 278.509, 116.0, &[0.80, 0.24, 0.94, 0.14], &[48.0, 44.0, 46.0], 17),
    ];
    for (ti, &(name, src_h, target_h, fracs, extras, seed)) in towers.iter().enumerate() {
        let Some(site) = pick_site(track, fracs, extras, 32.0) else { continue };
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let to_road = -site.f.right * site.side;
        let yaw = to_road.x.atan2(to_road.z);
        if !a8_prop(m, name, src_h, base, yaw, target_h) {
            let col = c3(mix3(th.building[ti % 3], th.building[2], 0.25), 1.0);
            tower_fallback(m, base, target_h * 0.70, col, seed, th);
        }
    }
    // A8 subway entrances on the sidewalk
    for (i, &frac) in [0.14f32, 0.50, 0.86].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 3.4;
        let Some(gy) = shelf_ground(Look::City, &f, s, len, side, extra) else { continue };
        let base = Vec3::new(f.pos.x, gy, f.pos.z) + f.right * (side * (half + extra));
        let to_road = -f.right * side;
        let yaw = to_road.x.atan2(to_road.z);
        if !a8_prop(m, "a8_subway", 5.963, base, yaw, 4.6) {
            subway_fallback(m, base, to_road, th);
        }
    }
    // A8 bamboo fences lining two garden stretches
    for (g, &frac) in [0.27f32, 0.60].iter().enumerate() {
        let s0 = len * frac;
        let f0 = track.frame(s0);
        let side = outer_side(&f0, if g == 0 { 1.0 } else { -1.0 });
        for k in 0..3i32 {
            let s = s0 + (k as f32 - 1.0) * 4.9;
            let f = track.frame(s);
            let extra = 4.6;
            let Some(gy) = shelf_ground(Look::City, &f, s, len, side, extra) else { continue };
            let base = Vec3::new(f.pos.x, gy, f.pos.z) + f.right * (side * (half + extra));
            let yaw = f.tangent.x.atan2(f.tangent.z);
            if !a8_prop(m, "a8_bamboo", 1.816, base, yaw, 1.25) {
                bamboo_fallback(m, base, hfwd(&f), th);
            }
        }
    }
}

fn grandstand(m: &mut Mesh, track: &Track, th: &Theme, look: Look) {
    let (ls, rs) = shelf_sides(look);
    if !ls && !rs {
        return;
    }
    let len = track.length;
    let half = track.half_width;
    let side = -1.0f32;
    let seg = 4.0f32;
    let s0 = 12.0f32;
    let base_col = c3(mix3(th.building[1], th.rock, 0.25), 0.92);
    let seat_col = c3(mix3(th.building[2], th.accent, 0.18), 0.85);
    let roof_col = c3(mix3(th.rock, [0.12, 0.13, 0.16], 0.45), 0.85);
    let post_col = c3(mix3(th.rock, th.building[0], 0.35), 0.8);
    let fascia = c3(th.accent, 1.0);
    let crowd_cols = [
        rgba(0.92, 0.92, 0.9, 1.0),
        c3(th.accent, 1.0),
        c3(th.neon_a, 1.0),
        c3(th.neon_b, 1.0),
        c3(mix3(th.sun_col, [1.0, 0.8, 0.5], 0.3), 1.0),
        c3(th.building[0], 1.0),
    ];
    let n = 11u32;
    for i in 0..n {
        let s = s0 + (i as f32 + 0.5) * seg;
        if s > len - 8.0 {
            break;
        }
        let f = track.frame(s);
        if 17.8 > shelf_cap(f.curvature, side) - 0.5 {
            continue;
        }
        let mut l = Mesh::new();
        let seg_half = seg * 0.5 - 0.04;
        for k in 0..5 {
            let extra = 6.4 + k as f32 * 1.85;
            let top = 1.5 + k as f32 * 1.25;
            let gy = shelf_height(look, extra, s, len) - 0.05;
            let half_h = ((top - gy).max(0.4)) * 0.5;
            let cy = gy + half_h;
            let col = if k % 2 == 0 { base_col } else { seat_col };
            l.box_at(Vec3::new(side * (half + extra), cy, 0.0), Vec3::new(0.98, half_h, seg_half), col, 0.0, false);
            // front lip stripe
            l.box_at(Vec3::new(side * (half + extra - 0.02), top + 0.06, 0.0), Vec3::new(0.22, 0.06, seg_half), fascia, 0.25, false);
            for j in 0..4u32 {
                let z = (j as f32 - 1.5) * (seg * 0.23) + (hash(i * 17 + k * 7 + j) - 0.5) * 0.45;
                let cc = crowd_cols[(hash(i * 31 + k * 13 + j * 5 + 3) * 5.99) as usize % crowd_cols.len()];
                let hh = 0.42 + hash(i * 23 + k * 11 + j) * 0.22;
                l.box_at(Vec3::new(side * (half + extra - 0.12), top + 0.12 + hh, z), Vec3::new(0.24, hh, 0.2), cc, 0.0, false);
            }
        }
        // back wall
        let back_x = side * (half + 16.9);
        l.box_at(Vec3::new(back_x, 4.4, 0.0), Vec3::new(0.35, 4.4, seg_half), base_col, 0.0, false);
        // roof supports + sloped canopy
        for sz in [-seg_half * 0.86, seg_half * 0.86] {
            let px = side * (half + 15.4);
            l.box_at(Vec3::new(px, 7.4, sz), Vec3::new(0.17, 2.8, 0.17), post_col, 0.0, false);
            l.box_at(Vec3::new(side * (half + 13.6), 8.2, sz), Vec3::new(1.9, 0.13, 0.13), post_col, 0.0, false);
        }
        let x_f = side * (half + 5.6);
        let x_b = side * (half + 17.0);
        let y_f = 8.9f32;
        let y_b = 10.6f32;
        let nrm = Vec3::new(-side * 0.34, 1.0, 0.0).normalize();
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        l.quad(p(x_f, y_f, -seg_half), p(x_b, y_b, -seg_half), p(x_b, y_b, seg_half), p(x_f, y_f, seg_half), nrm, roof_col, 0.0, false);
        l.quad(p(x_f, y_f - 0.22, -seg_half), p(x_f, y_f - 0.22, seg_half), p(x_b, y_b - 0.22, seg_half), p(x_b, y_b - 0.22, -seg_half), -nrm, c3(mix3(th.rock, [0.18, 0.19, 0.22], 0.5), 1.0), 0.0, false);
        l.box_at(Vec3::new(side * (half + 5.5), y_f - 0.12, 0.0), Vec3::new(0.14, 0.34, seg_half), fascia, 0.7, false);
        put_local(m, &l, &f, 0.0, 0.0);
    }
}

fn chevrons(m: &mut Mesh, track: &Track, th: &Theme, look: Look) {
    let len = track.length;
    let half = track.half_width;
    let (ls, rs) = shelf_sides(look);
    let yellow = c3([1.0, 0.78, 0.10], 1.0);
    let dark = rgba(0.06, 0.06, 0.07, 1.0);
    let post = c3([0.32, 0.32, 0.34], 1.0);
    let mut last = -1e9f32;
    let mut s = 28.0f32;
    while s < len - 12.0 {
        let f = track.frame(s);
        let curv = f.curvature;
        if curv.abs() > 0.0105 && s - last > 42.0 {
            let dir = curv.signum();
            let outer = -dir;
            let shelf_here = if outer < 0.0 { ls } else { rs };
            let mut placed = 0;
            for k in 0..3 {
                let ss = s - 10.0 + k as f32 * 5.0;
                if ss < 8.0 || ss > len - 5.0 || (track.id == 18 && in_monaco_tunnel(len, ss)) {
                    continue;
                }
                let ff = track.frame(ss);
                let extra = 3.4f32;
                if extra > shelf_cap(ff.curvature, outer) - 0.6 {
                    continue;
                }
                let d = outer * (half + extra);
                let gy = if shelf_here {
                    shelf_height(look, extra, ss, len)
                } else {
                    natural_drop(extra, look == Look::Coral)
                };
                let r = hright(&ff);
                let fw = hfwd(&ff);
                let base = Vec3::new(ff.pos.x, ff.pos.y + gy, ff.pos.z) + r * d;
                let right_vis = if dir > 0.0 { r } else { -r };
                let c = base + Vec3::Y * 2.1 - fw * 0.14;
                let (bw, bh) = (1.35f32, 0.78f32);
                let q = |x: f32, y: f32| c + right_vis * x + Vec3::Y * y;
                m.quad(q(-bw, -bh), q(bw, -bh), q(bw, bh), q(-bw, bh), -fw, yellow, 0.35, false);
                for ysign in [1.0f32, -1.0] {
                    let (ax, ay) = (-0.52f32, ysign * 0.5f32);
                    let (bx, by) = (0.5f32, 0.0f32);
                    let (dx, dy) = (bx - ax, by - ay);
                    let dl = (dx * dx + dy * dy).sqrt().max(1e-4);
                    let (px, py) = (-dy / dl * 0.25, dx / dl * 0.25);
                    let h = |x: f32, y: f32| q(x, y) - fw * 0.03;
                    m.quad(h(ax + px, ay + py), h(ax - px, ay - py), h(bx - px, by - py), h(bx + px, by + py), -fw, dark, 0.0, false);
                }
                for sx in [-0.78f32, 0.78] {
                    m.box_at(base + right_vis * sx + Vec3::Y * 0.95, Vec3::new(0.06, 0.95, 0.06), post, 0.0, false);
                }
                placed += 1;
            }
            let _ = placed;
            last = s;
        }
        s += 6.0;
    }
    let _ = th;
}

fn sunset_pier(m: &mut Mesh, track: &Track, th: &Theme) {
    let wood = c3(mix3(th.rock, [0.55, 0.36, 0.20], 0.65), 1.05);
    let wood_d = c3(mix3(th.rock, [0.34, 0.22, 0.12], 0.6), 0.95);
    let cream = c3([0.92, 0.88, 0.78], 1.0);
    let roof = c3(mix3(th.accent, [0.80, 0.22, 0.18], 0.5), 1.0);
    let neon_a = c3(th.neon_a, 1.0);
    let neon_b = c3(th.neon_b, 1.0);
    let steel = c3([0.72, 0.74, 0.78], 1.0);
    let board_cols = [neon_a, neon_b, c3([1.0, 0.85, 0.4], 1.0), c3([0.35, 0.85, 0.75], 1.0)];
    if let Some(site) = pick_site(track, &[0.44, 0.62, 0.78, 0.24], &[30.0, 38.0, 46.0], 30.0) {
        let mut l = Mesh::new();
        // pier deck on pilings
        for k in 0..9u32 {
            let z = -14.0 + k as f32 * 3.6;
            l.box_at(Vec3::new(0.0, 0.55, z), Vec3::new(4.4, 0.18, 1.74), if k % 2 == 0 { wood } else { wood_d }, 0.0, false);
            for sx in [-1.0f32, 1.0] {
                l.box_at(Vec3::new(sx * 4.0, -0.6, z), Vec3::new(0.22, 1.15, 0.22), wood_d, 0.0, false);
            }
        }
        // surf shack on the deck
        l.box_at(Vec3::new(0.0, 2.4, -8.0), Vec3::new(2.8, 1.7, 2.2), cream, 0.0, false);
        gable_roof(&mut l, 0.0, -8.0, 6.4, 5.2, 4.1, 1.8, roof, 0.0);
        l.box_at(Vec3::new(-2.85, 2.1, -8.0), Vec3::new(0.08, 1.2, 1.5), c3([0.10, 0.15, 0.2], 1.0), 0.0, false);
        // surfboards leaning on the shack
        for k in 0..4usize {
            let bx = -3.3 + k as f32 * 0.42;
            soft_box(&mut l, Vec3::new(bx, 2.0, -5.45), Vec3::new(0.16, 1.25, 0.06), board_cols[k]);
            soft_box(&mut l, Vec3::new(bx, 2.7, -5.45), Vec3::new(0.11, 0.55, 0.05), board_cols[k]);
        }
        // ferris wheel in the YZ plane (faces the road along local X)
        let wc = Vec3::new(0.0, 16.0, 5.0);
        let wr = 11.5f32;
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                tube(
                    &mut l,
                    Vec3::new(sx * 1.2, 0.6, 5.0 + sz * 5.5),
                    wc + Vec3::new(sx * 1.2, 0.0, 0.0),
                    0.26,
                    0.20,
                    steel,
                    steel,
                    6,
                    0.0,
                    0.0,
                );
            }
            let seg = 18usize;
            for i in 0..seg {
                let a0 = i as f32 / seg as f32 * TAU_2;
                let a1 = (i + 1) as f32 / seg as f32 * TAU_2;
                let p0 = wc + Vec3::new(sx * 1.35, a0.sin() * wr, a0.cos() * wr);
                let p1 = wc + Vec3::new(sx * 1.35, a1.sin() * wr, a1.cos() * wr);
                tube(&mut l, p0, p1, 0.16, 0.16, neon_a, neon_b, 5, 0.0, 0.0);
                tube(&mut l, wc + Vec3::new(sx * 1.35, 0.0, 0.0), p0, 0.08, 0.08, steel, steel, 4, 0.0, 0.0);
            }
        }
        l.box_at(wc, Vec3::new(2.2, 0.9, 0.9), steel, 0.0, false);
        let gond = [neon_a, neon_b, c3([1.0, 0.82, 0.36], 1.0), c3([0.95, 0.42, 0.55], 1.0)];
        for i in 0..9usize {
            let a = i as f32 / 9.0 * TAU_2;
            let p = wc + Vec3::new(0.0, a.sin() * wr, a.cos() * wr);
            l.box_at(p, Vec3::new(1.45, 0.75, 0.85), gond[i % 4], 0.0, false);
            l.box_at(p + Vec3::new(0.0, -0.95, 0.0), Vec3::new(1.0, 0.25, 0.6), wood_d, 0.0, false);
        }
        // entrance sign pylons
        for sx in [-1.0f32, 1.0] {
            tube(
                &mut l,
                Vec3::new(sx * 3.5, 0.6, -15.0),
                Vec3::new(sx * 3.5, 7.2, -15.0),
                0.22,
                0.18,
                wood_d,
                wood,
                6,
                0.0,
                0.0,
            );
        }
        l.box_at(Vec3::new(0.0, 7.4, -15.0), Vec3::new(4.4, 0.7, 0.28), neon_a, 1.0, false);
        put_local(m, &l, &site.f, site.side * (track.half_width + site.extra), site.ground - site.f.pos.y);
    }
    // promenade surfboard banners along the waterfront shelf
    let len = track.length;
    for i in 0..5u32 {
        let s = len * (0.12 + i as f32 * 0.18);
        let f = track.frame(s);
        let extra = 6.5;
        let Some(gy) = shelf_ground(Look::Coast, &f, s, len, -1.0, extra) else { continue };
        let mut p = Mesh::new();
        p.box_at(Vec3::new(0.0, 2.6, 0.0), Vec3::new(0.12, 2.6, 0.12), wood_d, 0.0, false);
        p.box_at(Vec3::new(0.0, 5.25, 0.0), Vec3::new(0.42, 0.18, 0.42), neon_b, 1.0, false);
        soft_box(&mut p, Vec3::new(0.0, 3.7, 0.5), Vec3::new(0.08, 1.0, 0.32), board_cols[(i as usize) % 4]);
        put_local(m, &p, &f, -(track.half_width + extra), gy - f.pos.y);
    }
}

fn neon_canyon_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let neon_a = c3(th.neon_a, 1.0);
    let neon_b = c3(th.neon_b, 1.0);
    let dark = c3([0.055, 0.06, 0.09], 1.0);
    let steel = c3([0.28, 0.30, 0.36], 1.0);
    let glass = c3(mix3(th.building[2], [0.15, 0.25, 0.42], 0.5), 1.15);
    // Reactor spire with stacked glow rings and orbiting hologram diamonds
    if let Some(site) = pick_site(track, &[0.38, 0.58, 0.78, 0.20], &[30.0, 38.0, 46.0], 28.0) {
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 1.0, 0.0), Vec3::new(9.0, 1.0, 9.0), dark, 0.0, false);
        l.box_at(Vec3::new(0.0, 2.0, 0.0), Vec3::new(6.6, 0.35, 6.6), steel, 0.0, false);
        tube(&mut l, Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 36.0, 0.0), 3.6, 1.5, glass, glass, 10, GLASS_KIND, 0.03);
        tube(&mut l, Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, 34.0, 0.0), 1.1, 0.55, neon_a, neon_b, 8, 1.0, 0.0);
        for (ri, &ry) in [8.0f32, 14.0, 20.0, 26.0, 31.0].iter().enumerate() {
            let rr = 6.4 - ri as f32 * 0.95;
            let col = if ri % 2 == 0 { neon_a } else { neon_b };
            let segs = 18usize;
            for k in 0..segs {
                let a0 = k as f32 / segs as f32 * TAU_2;
                let a1 = (k + 1) as f32 / segs as f32 * TAU_2;
                let p0 = Vec3::new(a0.cos() * rr, ry, a0.sin() * rr);
                let p1 = Vec3::new(a1.cos() * rr, ry, a1.sin() * rr);
                tube(&mut l, p0, p1, 0.30, 0.30, col, col, 5, 1.0, 0.0);
            }
            for k in 0..4u32 {
                let a = k as f32 * TAU_2 / 4.0 + ri as f32 * 0.4;
                tube(
                    &mut l,
                    Vec3::new(a.cos() * 2.6, ry, a.sin() * 2.6),
                    Vec3::new(a.cos() * rr, ry, a.sin() * rr),
                    0.14,
                    0.12,
                    steel,
                    steel,
                    4,
                    0.0,
                    0.0,
                );
            }
        }
        cone(&mut l, Vec3::new(0.0, 35.5, 0.0), 1.7, 6.5, dark, 8);
        tube(&mut l, Vec3::new(0.0, 41.5, 0.0), Vec3::new(0.0, 49.0, 0.0), 0.22, 0.12, steel, steel, 5, 0.0, 0.0);
        l.box_at(Vec3::new(0.0, 49.3, 0.0), Vec3::new(0.5, 0.5, 0.5), neon_b, 1.0, false);
        for (k, &(dx, dy, dz, s)) in [
            (7.0f32, 24.0f32, 3.0f32, 2.6f32),
            (-8.0, 17.0, -4.0, 2.0),
            (4.0, 33.0, -6.0, 1.7),
        ]
        .iter()
        .enumerate()
        {
            let c = Vec3::new(dx, dy, dz);
            let col = if k % 2 == 0 { neon_a } else { neon_b };
            let mut lower = Mesh::new();
            cone(&mut lower, Vec3::ZERO, s * 0.72, s, col, 4);
            let inv = Mat4::from_translation(c) * Mat4::from_rotation_x(std::f32::consts::PI);
            l.append(&lower, &inv, None);
            cone(&mut l, c, s * 0.72, s, col, 4);
        }
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // angular neon obelisk pylons flanking the road
    let len = track.length;
    for i in 0..8u32 {
        let s = len * (0.08 + i as f32 * 0.11);
        let f = track.frame(s);
        for side in [-1.0f32, 1.0] {
            let extra = 5.2;
            let Some(gy) = shelf_ground(Look::City, &f, s, len, side, extra) else { continue };
            let col = if i % 2 == 0 { neon_a } else { neon_b };
            let mut l = Mesh::new();
            l.box_at(Vec3::new(0.0, 3.4, 0.0), Vec3::new(0.5, 3.4, 0.5), dark, 0.0, false);
            l.box_at(Vec3::new(0.0, 7.0, 0.0), Vec3::new(0.15, 2.2, 1.5), col, 1.0, false);
            l.box_at(Vec3::new(0.0, 6.2, 0.0), Vec3::new(0.35, 0.5, 0.5), steel, 0.0, false);
            put_local(m, &l, &f, side * (track.half_width + extra), gy - f.pos.y);
        }
    }
}

fn ice_pass_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let ice = c3(mix3([0.72, 0.88, 1.0], th.neon_b, 0.25), 1.0);
    let ice_d = c3(mix3([0.45, 0.66, 0.86], th.rock, 0.2), 1.0);
    let white = c3([0.92, 0.96, 1.0], 1.0);
    let half = track.half_width;
    let len = track.length;
    // faceted ice gateway spanning the road
    for (gi, &frac) in [0.32f32, 0.70].iter().enumerate() {
        let f = track.frame(len * frac);
        if shelf_cap(f.curvature, -1.0) < 3.2 || shelf_cap(f.curvature, 1.0) < 3.2 {
            continue;
        }
        let mut l = Mesh::new();
        let span = half + 2.2;
        for sx in [-1.0f32, 1.0] {
            tube(
                &mut l,
                Vec3::new(sx * span, 0.0, 0.0),
                Vec3::new(sx * (span + 0.4), 8.0, 0.0),
                1.7,
                1.05,
                ice_d,
                ice,
                6,
                GLASS_KIND,
                0.05,
            );
            tube(&mut l, Vec3::new(sx * (span + 0.4), 8.0, 0.0), Vec3::new(sx * (span + 0.4), 12.2, 0.0), 1.15, 0.03, ice, white, 6, GLASS_KIND, 0.0);
            for k in 0..3u32 {
                let a = k as f32 * 2.1 + gi as f32;
                let base = Vec3::new(sx * (span + 1.8 + k as f32 * 0.7), 0.0, a.cos() * 1.4);
                tube(&mut l, base, base + Vec3::Y * (3.2 + hash(k + gi as u32 * 7) * 2.4), 0.65, 0.03, if k % 2 == 0 { ice } else { white }, ice, 5, GLASS_KIND, 0.0);
            }
        }
        let seg = 6usize;
        for k in 0..seg {
            let a0 = std::f32::consts::PI * k as f32 / seg as f32;
            let a1 = std::f32::consts::PI * (k + 1) as f32 / seg as f32;
            let p0 = Vec3::new(a0.cos() * span, 8.0 + a0.sin() * 5.2, 0.0);
            let p1 = Vec3::new(a1.cos() * span, 8.0 + a1.sin() * 5.2, 0.0);
            tube(&mut l, p0, p1, 1.15, 1.15, ice, if k % 2 == 0 { ice } else { white }, 6, GLASS_KIND, 0.0);
            let pm = (p0 + p1) * 0.5;
            tube(&mut l, pm, pm - Vec3::Y * (2.0 + hash(k as u32 * 7 + gi as u32) * 1.8), 0.34, 0.02, white, ice, 5, GLASS_KIND, 0.0);
        }
        put_local(m, &l, &f, 0.0, 0.0);
    }
    // frozen palace on snow mounds beside the pass
    let snow_lo = c3(mix3(th.rock, [0.62, 0.72, 0.84], 0.55), 0.95);
    for (i, &frac) in [0.20f32, 0.55, 0.86].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 24.0 + hash(i * 7 + 3) * 12.0;
        let p = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, p.x, p.z, 16.0) {
            continue;
        }
        let base_y = f.pos.y + 0.55;
        let b = Vec3::new(p.x, base_y, p.z);
        blob(m, b - Vec3::Y * 3.0, 14.0, 4.2, 14.0, i * 11 + 3, snow_lo, white, ROCK_KIND, 0.22);
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 3.2, 0.0), Vec3::new(6.0, 3.2, 5.0), ice_d, 0.0, false);
        l.box_at(Vec3::new(0.0, 6.7, 0.0), Vec3::new(6.6, 0.35, 5.6), white, 0.0, false);
        for (ti, &(tx, tz, th_)) in [
            (-4.5f32, -3.0f32, 18.0f32),
            (4.5, -3.0, 21.0),
            (-4.5, 3.0, 16.0),
            (4.5, 3.0, 19.0),
            (0.0, 0.0, 27.0),
        ]
        .iter()
        .enumerate()
        {
            let col = if ti % 2 == 0 { ice } else { ice_d };
            tube(&mut l, Vec3::new(tx, 6.4, tz), Vec3::new(tx, 6.4 + th_ * 0.62, tz), 1.8, 1.25, col, ice, 6, GLASS_KIND, 0.04);
            tube(&mut l, Vec3::new(tx, 6.4 + th_ * 0.62, tz), Vec3::new(tx, 6.4 + th_, tz), 1.25, 0.04, ice, white, 6, GLASS_KIND, 0.0);
            l.box_at(Vec3::new(tx, 6.4 + th_ * 0.62, tz), Vec3::new(1.34, 0.22, 1.34), white, 0.0, false);
        }
        for k in 0..4usize {
            let z = -3.0 + k as f32 * 2.0;
            l.box_at(Vec3::new(-6.05, 3.4, z), Vec3::new(0.10, 1.9, 0.62), c3([0.72, 0.94, 1.0], 1.0), 1.0, false);
            l.box_at(Vec3::new(6.05, 3.4, z), Vec3::new(0.10, 1.9, 0.62), c3([0.72, 0.94, 1.0], 1.0), 1.0, false);
        }
        let yaw = hash(i * 5 + 1) * TAU_2;
        m.append(&l, &(Mat4::from_translation(b) * Mat4::from_rotation_y(yaw)), None);
    }
}

fn coral_reef_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let coral_a = c3(mix3([1.0, 0.42, 0.38], th.neon_a, 0.35), 1.1);
    let coral_b = c3(mix3([1.0, 0.72, 0.42], th.neon_b, 0.3), 1.1);
    let coral_c = c3(mix3(th.neon_b, [0.75, 0.45, 0.95], 0.4), 1.1);
    let shell = c3([0.96, 0.88, 0.86], 1.0);
    let shell_d = c3([0.82, 0.62, 0.66], 1.0);
    let pearl = c3([0.95, 0.97, 1.0], 1.0);
    let cols = [coral_a, coral_b, coral_c];
    // branching coral trees on reef stacks
    for i in 0..5u32 {
        let s = len * (0.12 + i as f32 * 0.18) + hash(i * 3 + 1) * 40.0;
        let f = track.frame(s % len);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 22.0 + hash(i * 11 + 4) * 14.0;
        let q = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, q.x, q.z, 18.0) {
            continue;
        }
        let b = Vec3::new(q.x, sea_y, q.z);
        cliff(m, b, 9.0 + hash(i * 5 + 2) * 4.0, 4.2 + hash(i * 7 + 3) * 2.6, i * 13 + 8, th, false);
        let mut l = Mesh::new();
        let col = cols[i as usize % 3];
        let col2 = cols[(i as usize + 1) % 3];
        for k in 0..5u32 {
            let ang = k as f32 * TAU_2 / 5.0 + hash(i * 17 + k) * 0.6;
            let lean = Vec3::new(ang.cos(), 0.0, ang.sin());
            let b0 = Vec3::new(0.0, 3.4, 0.0) + lean * 1.2;
            let b1 = b0 + lean * (4.0 + hash(k + i * 9) * 3.0) + Vec3::Y * (7.5 + hash(k + i * 5 + 2) * 4.0);
            tube(&mut l, b0, b1, 0.85, 0.42, col, col2, 6, 0.0, 0.06);
            let t1 = b0 + lean * 2.2 + Vec3::Y * 5.0;
            let t2 = t1 - lean * 2.6 + Vec3::Y * 4.0 + Vec3::new(-lean.z, 0.0, lean.x) * 2.2;
            tube(&mut l, t1, t2, 0.46, 0.20, col2, col, 5, 0.0, 0.04);
            blob(&mut l, b1, 0.9, 0.7, 0.9, i * 31 + k, col2, col, 0.0, 0.3);
        }
        tube(&mut l, Vec3::new(0.0, 3.5, 0.0), Vec3::new(0.0, 12.0, 0.0), 1.5, 0.7, col, col2, 7, 0.0, 0.05);
        blob(&mut l, Vec3::new(0.0, 13.2, 0.0), 1.7, 1.4, 1.7, i * 37 + 2, col2, col, 0.0, 0.35);
        m.append(&l, &Mat4::from_translation(b), None);
    }
    // giant open clam with a pearl on a reef island
    let island = [0.42f32, 0.62, 0.28, 0.80].iter().enumerate().find_map(|(i, &frac)| {
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let q = f.pos + f.right * (side * (half + 30.0));
        clear_of_track(track, q.x, q.z, 22.0).then_some(q)
    });
    if let Some(q) = island {
        let b = Vec3::new(q.x, sea_y, q.z);
        cliff(m, b, 13.0, 5.0, 91, th, false);
        let mut l = Mesh::new();
        blob(&mut l, Vec3::new(0.0, 6.3, 0.0), 8.5, 2.6, 7.0, 3, shell_d, shell, 0.0, 0.18);
        let mut up = Mesh::new();
        blob(&mut up, Vec3::ZERO, 8.2, 2.2, 6.8, 7, shell, shell_d, 0.0, 0.18);
        let tilt = Mat4::from_translation(Vec3::new(0.0, 6.8, -4.2)) * Mat4::from_rotation_x(-0.95);
        l.append(&up, &tilt, None);
        for k in -4..=4i32 {
            let x = k as f32 * 1.8;
            tube(
                &mut l,
                Vec3::new(x * 0.35, 6.4, -0.5),
                Vec3::new(x, 6.9 + (1.0 - (k as f32 / 4.2).abs()) * 1.2, 5.2),
                0.22,
                0.16,
                shell_d,
                shell,
                5,
                0.0,
                0.0,
            );
        }
        blob(&mut l, Vec3::new(0.0, 8.6, 0.8), 2.5, 2.4, 2.4, 5, c3([0.88, 0.92, 1.0], 1.0), pearl, 0.0, 0.06);
        m.append(&l, &Mat4::from_translation(b), None);
    }
}

fn obsidian_dunes_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let glass = c3([0.075, 0.065, 0.11], 1.0);
    let glass_hi = c3([0.20, 0.16, 0.30], 1.0);
    let ember = c3(mix3(th.neon_a, [1.0, 0.42, 0.12], 0.55), 1.0);
    let lava = c3([1.0, 0.35, 0.08], 1.0);
    // volcanic glass cluster rising from a glowing fissure
    if let Some(site) = pick_site(track, &[0.40, 0.60, 0.22, 0.80], &[34.0, 42.0, 28.0], 30.0) {
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        let mut l = Mesh::new();
        for k in 0..10u32 {
            let a = k as f32 / 10.0 * TAU_2;
            l.box_at(Vec3::new(a.cos() * 13.5, 0.0, a.sin() * 13.5), Vec3::new(2.4, 0.45, 2.4), glass_hi, 0.0, false);
        }
        tube(&mut l, Vec3::new(0.0, 0.02, 0.0), Vec3::new(0.0, 0.14, 0.0), 12.2, 11.4, lava, ember, 16, 1.0, 0.0);
        for k in 0..7u32 {
            let a = k as f32 / 7.0 * TAU_2 + 0.25;
            let rad = if k == 0 { 0.0 } else { 5.5 + hash(k * 3 + 1) * 2.5 };
            let h = if k == 0 { 34.0 } else { 13.0 + hash(k * 7 + 2) * 11.0 };
            let r = if k == 0 { 3.4 } else { 1.5 + hash(k * 5 + 3) * 1.2 };
            let mut s = Mesh::new();
            cone(&mut s, Vec3::ZERO, r, h * 0.72, glass, 5);
            tube(&mut s, Vec3::Y * (h * 0.72), Vec3::Y * h, r * 0.62, 0.05, glass_hi, glass, 5, 0.0, 0.0);
            tube(&mut s, Vec3::Y * (h * 0.30), Vec3::Y * (h * 0.34), r * 0.82, r * 0.78, ember, ember, 5, 1.0, 0.0);
            tube(&mut s, Vec3::Y * (h * 0.52), Vec3::Y * (h * 0.545), r * 0.66, r * 0.64, lava, lava, 5, 1.0, 0.0);
            let tilt_x = (hash(k * 11 + 4) - 0.5) * 0.42;
            let tilt_z = (hash(k * 13 + 5) - 0.5) * 0.42;
            let mtx = Mat4::from_translation(Vec3::new(a.cos() * rad, 0.2, a.sin() * rad))
                * Mat4::from_rotation_y(a)
                * Mat4::from_rotation_x(tilt_x)
                * Mat4::from_rotation_z(tilt_z);
            l.append(&s, &mtx, None);
        }
        m.append(&l, &Mat4::from_translation(base), None);
    }
    // jagged obsidian arches over the road
    for &frac in [0.26f32, 0.66].iter() {
        let f = track.frame(track.length * frac);
        if shelf_cap(f.curvature, -1.0) < 3.0 || shelf_cap(f.curvature, 1.0) < 3.0 {
            continue;
        }
        let half = track.half_width;
        let span = half + 2.6;
        let mut l = Mesh::new();
        for sx in [-1.0f32, 1.0] {
            tube(&mut l, Vec3::new(sx * span, 0.0, 0.0), Vec3::new(sx * span, 3.4, 0.0), 1.5, 1.25, glass_hi, glass, 5, 0.0, 0.0);
            tube(&mut l, Vec3::new(sx * span, 3.4, 0.0), Vec3::new(sx * (span - 0.4), 7.0, 0.0), 1.25, 0.95, glass, glass_hi, 5, 0.0, 0.0);
        }
        let pts = [(-span, 7.0f32), (-half * 0.55, 8.4), (0.0, 7.4), (half * 0.55, 8.6), (span, 7.0)];
        for w in pts.windows(2) {
            tube(&mut l, Vec3::new(w[0].0, w[0].1, 0.0), Vec3::new(w[1].0, w[1].1, 0.0), 0.85, 0.85, glass, glass_hi, 5, 0.0, 0.0);
        }
        tube(&mut l, Vec3::new(-half * 0.6, 7.9, 0.0), Vec3::new(0.0, 7.35, 0.0), 0.22, 0.18, lava, ember, 5, 1.0, 0.0);
        tube(&mut l, Vec3::new(0.0, 7.35, 0.0), Vec3::new(half * 0.6, 8.1, 0.0), 0.18, 0.22, ember, lava, 5, 1.0, 0.0);
        put_local(m, &l, &f, 0.0, 0.0);
    }
}

fn storm_cape_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let dark = c3(mix3(th.rock, [0.09, 0.11, 0.15], 0.55), 0.9);
    let steel = c3([0.46, 0.50, 0.56], 1.0);
    let glow = c3(mix3(th.neon_b, [0.5, 0.82, 1.0], 0.55), 1.0);
    let white = c3([0.86, 0.89, 0.93], 1.0);
    for (i, &frac) in [0.20f32, 0.50, 0.80].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 26.0 + hash(i * 7 + 1) * 10.0;
        let q = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, q.x, q.z, 21.0) {
            continue;
        }
        let b = Vec3::new(q.x, sea_y, q.z);
        cliff(m, b, 12.0, 12.5, i * 19 + 5, th, false);
        let top = b + Vec3::Y * 11.4;
        let mut l = Mesh::new();
        if i % 2 == 0 {
            // storm harvester: lightning mast with coil rings and jagged bolts
            l.box_at(Vec3::new(0.0, 1.2, 0.0), Vec3::new(4.6, 1.2, 4.6), dark, 0.0, false);
            tube(&mut l, Vec3::new(0.0, 2.4, 0.0), Vec3::new(0.0, 28.0, 0.0), 0.85, 0.28, dark, steel, 7, 0.0, 0.0);
            for (ri, &ry) in [9.0f32, 14.0, 19.0, 23.5].iter().enumerate() {
                let rr = 3.8 - ri as f32 * 0.55;
                for k in 0..12u32 {
                    let a0 = k as f32 / 12.0 * TAU_2;
                    let a1 = (k + 1) as f32 / 12.0 * TAU_2;
                    tube(
                        &mut l,
                        Vec3::new(a0.cos() * rr, ry, a0.sin() * rr),
                        Vec3::new(a1.cos() * rr, ry, a1.sin() * rr),
                        0.22,
                        0.22,
                        steel,
                        steel,
                        5,
                        0.0,
                        0.0,
                    );
                }
            }
            blob(&mut l, Vec3::new(0.0, 29.2, 0.0), 1.9, 1.9, 1.9, i * 7 + 2, glow, white, 1.0, 0.18);
            for k in 0..3u32 {
                let a = k as f32 * TAU_2 / 3.0 + 0.4;
                let dir = Vec3::new(a.cos(), 0.0, a.sin());
                let mut p = Vec3::new(0.0, 28.4, 0.0);
                for j in 0..4u32 {
                    let sidev = Vec3::new(-dir.z, 0.0, dir.x);
                    let np = p + dir * (3.2 + j as f32 * 0.8)
                        - Vec3::Y * (4.6 + hash(k * 7 + j) * 1.4)
                        + sidev * ((hash(k * 11 + j * 3) - 0.5) * 3.4);
                    tube(&mut l, p, np, 0.26, 0.16, glow, white, 4, 0.9, 0.0);
                    p = np;
                }
            }
        } else {
            // shipwreck: tilted hull ribs and broken mast
            let rust = c3(mix3(th.rock, [0.42, 0.24, 0.16], 0.5), 0.95);
            let mut rib = Mesh::new();
            for k in 0..6u32 {
                let z = -10.0 + k as f32 * 4.0;
                let w = 5.0 - (k as f32 / 5.0) * 2.0;
                for sgn in [-1.0f32, 1.0] {
                    tube(&mut rib, Vec3::new(0.0, 0.0, z), Vec3::new(sgn * w, 0.4, z), 0.32, 0.28, rust, dark, 5, 0.0, 0.0);
                    tube(&mut rib, Vec3::new(sgn * w, 0.4, z), Vec3::new(sgn * w * 1.25, 1.0 + w * 1.5, z), 0.28, 0.22, rust, dark, 5, 0.0, 0.0);
                }
                tube(&mut rib, Vec3::new(0.0, 0.0, z), Vec3::new(0.0, -3.2, z), 0.36, 0.24, rust, dark, 5, 0.0, 0.0);
            }
            tube(&mut rib, Vec3::new(0.0, 0.1, -11.5), Vec3::new(0.0, 0.1, 11.5), 0.34, 0.22, rust, dark, 5, 0.0, 0.0);
            tube(&mut rib, Vec3::new(0.0, 0.5, -1.0), Vec3::new(3.5, 13.0, -2.5), 0.34, 0.20, dark, dark, 5, 0.0, 0.0);
            let mtx = Mat4::from_translation(Vec3::new(0.0, 1.2, 0.0)) * Mat4::from_rotation_z(0.42) * Mat4::from_rotation_y(0.6);
            l.append(&rib, &mtx, None);
        }
        m.append(&l, &Mat4::from_translation(top), None);
    }
}

fn amethyst_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let rock = c3(mix3(th.rock, [0.24, 0.20, 0.34], 0.55), 0.95);
    let rock_d = c3(mix3(th.rock, [0.12, 0.10, 0.18], 0.5), 0.85);
    let a = c3(mix3(th.prop_hi, [0.72, 0.45, 1.0], 0.45), 1.15);
    let b = c3(mix3(th.neon_a, [0.90, 0.62, 1.0], 0.4), 1.15);
    let c = c3(mix3(th.neon_b, [0.55, 0.55, 1.0], 0.35), 1.15);
    let hot = c3([0.92, 0.82, 1.0], 1.0);
    let cols = [a, b, c, hot];
    // cracked-open geodes: ring of rock shards around a giant amethyst cluster
    for (i, &frac) in [0.16f32, 0.42, 0.70, 0.90].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 25.0 + hash(i * 7 + 2) * 12.0;
        let q = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, q.x, q.z, 22.0) {
            continue;
        }
        let b0 = Vec3::new(q.x, sea_y + 2.0, q.z);
        let rad = 13.0 + hash(i * 5 + 1) * 4.0;
        for k in 0..10u32 {
            let ang = k as f32 / 10.0 * TAU_2 + hash(i * 17 + k) * 0.25;
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let h = 8.0 + hash(i * 23 + k * 3 + 1) * 7.0;
            let mut sh = Mesh::new();
            cone(&mut sh, Vec3::ZERO, 3.6 + hash(k * 5 + i) * 1.6, h, if k % 2 == 0 { rock } else { rock_d }, 5);
            let tilt = Mat4::from_rotation_y(ang) * Mat4::from_rotation_z(-0.35 - hash(k + i * 9) * 0.25);
            let mtx = Mat4::from_translation(b0 + dir * rad) * tilt;
            m.append(&sh, &mtx, None);
        }
        let mut l = Mesh::new();
        tube(&mut l, Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 2.0, 0.0), 10.0, 9.0, rock_d, rock, 12, 0.0, 0.05);
        for k in 0..13u32 {
            let ang = k as f32 / 13.0 * TAU_2 + hash(k * 7 + i) * 0.5;
            let rad0 = if k % 4 == 0 { 0.8 } else { 3.0 + hash(k * 3 + i * 5) * 3.2 };
            let h = if k % 4 == 0 { 18.0 + hash(k + i) * 5.0 } else { 10.0 + hash(k * 11 + i) * 8.0 };
            let r = 1.0 + hash(k * 13 + i * 7) * 1.2;
            let lean = Vec3::new(ang.cos(), 0.0, ang.sin()) * (rad0 * 0.55);
            let base = Vec3::new(ang.cos() * rad0, 1.5, ang.sin() * rad0);
            let tip = base + lean + Vec3::Y * h;
            let c0 = cols[(k as usize + i as usize) % 4];
            let c1 = cols[(k as usize + i as usize + 1) % 4];
            tube(&mut l, base, tip, r, 0.04, c0, c1, 6, GLASS_KIND, 0.0);
        }
        m.append(&l, &Mat4::from_translation(b0), None);
    }
}

fn ceres_harbor_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let hull = c3(mix3(th.building[0], [0.34, 0.40, 0.48], 0.5), 1.0);
    let hull_d = c3(mix3(th.building[1], [0.16, 0.19, 0.25], 0.5), 0.95);
    let steel = c3([0.62, 0.65, 0.70], 1.0);
    let orange = c3(mix3(th.accent, [0.95, 0.52, 0.16], 0.5), 1.0);
    let glow = c3(th.neon_b, 1.0);
    let window = c3([0.95, 0.82, 0.45], 1.0);
    // orbital mining harbor: twin ore silos, sky gantry, command dome, cargo pods
    if let Some(site) = pick_site(track, &[0.36, 0.60, 0.80, 0.22], &[30.0, 38.0, 46.0], 30.0) {
        let mut l = Mesh::new();
        for sx in [-1.0f32, 1.0] {
            tube(&mut l, Vec3::new(sx * 9.0, 0.0, 0.0), Vec3::new(sx * 9.0, 17.0, 0.0), 6.2, 6.2, hull_d, hull, 12, 0.0, 0.02);
            for k in 0..3u32 {
                let y = 4.0 + k as f32 * 5.0;
                tube(&mut l, Vec3::new(sx * 9.0, y, 0.0), Vec3::new(sx * 9.0, y + 0.6, 0.0), 6.45, 6.45, steel, steel, 12, 0.0, 0.0);
            }
            blob(&mut l, Vec3::new(sx * 9.0, 17.4, 0.0), 6.2, 3.4, 6.2, 7 + sx as u32, hull, hull_d, 0.0, 0.04);
            l.box_at(Vec3::new(sx * 9.0, 20.8, 0.0), Vec3::new(0.28, 1.4, 0.28), glow, 1.0, false);
            l.box_at(Vec3::new(sx * 9.0 - sx * 6.28, 10.5, 0.0), Vec3::new(0.12, 4.6, 0.8), window, 0.6, false);
        }
        l.box_at(Vec3::new(0.0, 13.5, 0.0), Vec3::new(9.0, 0.55, 1.8), steel, 0.0, false);
        tube(&mut l, Vec3::new(-9.0, 12.0, 2.6), Vec3::new(9.0, 12.0, 2.6), 0.75, 0.75, orange, orange, 8, 0.0, 0.0);
        l.box_at(Vec3::new(0.0, 15.2, 0.0), Vec3::new(2.4, 1.6, 2.4), hull_d, 0.0, false);
        l.box_at(Vec3::new(0.0, 15.2, 2.45), Vec3::new(1.8, 1.0, 0.08), glow, 1.0, false);
        blob(&mut l, Vec3::new(0.0, 1.6, -11.0), 5.4, 4.2, 5.4, 11, hull, steel, 0.0, 0.05);
        l.box_at(Vec3::new(0.0, 1.4, -15.2), Vec3::new(3.4, 1.4, 1.2), hull_d, 0.0, false);
        l.box_at(Vec3::new(0.0, 1.7, -16.45), Vec3::new(2.4, 0.8, 0.08), window, 0.6, false);
        tube(&mut l, Vec3::new(0.0, 6.0, -11.0), Vec3::new(0.0, 15.5, -11.0), 0.22, 0.10, steel, steel, 6, 0.0, 0.0);
        l.box_at(Vec3::new(0.0, 15.8, -11.0), Vec3::new(0.45, 0.45, 0.45), glow, 1.0, false);
        let pod_cols = [orange, glow, steel, hull];
        for k in 0..6u32 {
            let x = -13.0 + (k % 3) as f32 * 3.4;
            let z = 11.0 + (k / 3) as f32 * 3.0;
            l.box_at(Vec3::new(x, 1.6, z), Vec3::new(1.6, 1.6, 1.4), pod_cols[k as usize % 4], 0.0, false);
        }
        let yaw = if site.side > 0.0 { std::f32::consts::PI } else { 0.0 };
        let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
        m.append(&l, &(Mat4::from_translation(base) * Mat4::from_rotation_y(yaw)), None);
    }
}

fn silicon_hills_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let board = c3([0.075, 0.14, 0.11], 1.0);
    let board_hi = c3([0.12, 0.24, 0.18], 1.0);
    let gold = c3([0.95, 0.76, 0.30], 1.0);
    let trace = c3(mix3(th.neon_a, [0.35, 0.95, 0.75], 0.5), 1.0);
    let silicon = c3([0.34, 0.38, 0.48], 1.0);
    let glow = c3(th.neon_b, 1.0);
    let white = c3([0.88, 0.91, 0.94], 1.0);
    let steel = c3([0.60, 0.64, 0.70], 1.0);
    // giant microchip monument on a plinth
    if let Some(site) = pick_site(track, &[0.42, 0.62, 0.24, 0.82], &[34.0, 42.0, 28.0], 32.0) {
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 1.2, 0.0), Vec3::new(24.0, 1.2, 24.0), c3(mix3(th.rock, [0.20, 0.21, 0.24], 0.5), 0.9), 0.0, false);
        l.box_at(Vec3::new(0.0, 2.6, 0.0), Vec3::new(20.5, 1.4, 20.5), board, 0.0, false);
        l.box_at(Vec3::new(0.0, 4.05, 0.0), Vec3::new(20.5, 0.10, 20.5), board_hi, 0.0, false);
        l.box_at(Vec3::new(0.0, 4.6, 0.0), Vec3::new(7.2, 0.5, 7.2), silicon, 0.0, false);
        l.box_at(Vec3::new(0.0, 5.15, 0.0), Vec3::new(4.6, 0.25, 4.6), c3([0.72, 0.74, 0.80], 1.0), 0.0, false);
        for k in -9..=9i32 {
            let t = k as f32 * 2.0;
            for sgn in [-1.0f32, 1.0] {
                l.box_at(Vec3::new(t, 1.25, sgn * 21.1), Vec3::new(0.30, 0.35, 1.0), gold, 0.0, false);
                l.box_at(Vec3::new(sgn * 21.1, 1.25, t), Vec3::new(1.0, 0.35, 0.30), gold, 0.0, false);
            }
        }
        for k in 0..8u32 {
            let a = k as f32 / 8.0 * TAU_2;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(-dir.z, 0.0, dir.x);
            for j in 0..2u32 {
                let p0 = dir * 7.6 + side * ((j as f32 - 0.5) * 1.8) + Vec3::Y * 4.25;
                let p1 = dir * (15.5 + j as f32 * 2.6) + side * ((j as f32 - 0.5) * 1.8) + Vec3::Y * 4.25;
                tube(&mut l, p0, p1, 0.12, 0.12, if j == 0 { trace } else { glow }, trace, 4, 1.0, 0.0);
                l.box_at(p1, Vec3::new(0.42, 0.12, 0.42), gold, 0.0, false);
            }
        }
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // server monoliths with LED strips and comms dish
    if let Some(site) = pick_site(track, &[0.66, 0.26, 0.82, 0.50], &[30.0, 38.0, 44.0], 26.0) {
        let mut l = Mesh::new();
        let cols = [
            c3(mix3(th.building[1], [0.2, 0.3, 0.4], 0.5), 1.0),
            c3(mix3(th.building[2], [0.3, 0.35, 0.4], 0.5), 1.0),
        ];
        for k in 0..3u32 {
            let x = (k as f32 - 1.0) * 8.0;
            let h = 16.0 + hash(k * 7 + 3) * 9.0;
            let col = cols[k as usize % 2];
            l.box_at(Vec3::new(x, h * 0.5, 0.0), Vec3::new(3.0, h * 0.5, 4.2), col, 0.0, false);
            l.box_at(Vec3::new(x, h + 0.25, 0.0), Vec3::new(3.2, 0.25, 4.4), c3([0.2, 0.22, 0.26], 1.0), 0.0, false);
            for j in 0..7u32 {
                let y = 2.0 + j as f32 * (h - 3.0) / 7.0;
                l.box_at(Vec3::new(x, y, 4.25), Vec3::new(2.1, 0.12, 0.06), if (j + k) % 2 == 0 { glow } else { trace }, 1.0, false);
                l.box_at(Vec3::new(x, y, -4.25), Vec3::new(2.1, 0.12, 0.06), if (j + k) % 2 == 0 { trace } else { glow }, 1.0, false);
            }
        }
        tube(&mut l, Vec3::new(13.0, 0.0, 0.0), Vec3::new(13.0, 12.0, 0.0), 0.35, 0.22, white, white, 6, 0.0, 0.0);
        let mut dish = Mesh::new();
        blob(&mut dish, Vec3::ZERO, 3.4, 0.55, 3.4, 5, white, steel, 0.0, 0.04);
        let tilt = Mat4::from_translation(Vec3::new(13.0, 12.6, 0.0)) * Mat4::from_rotation_z(0.9);
        l.append(&dish, &tilt, None);
        l.box_at(Vec3::new(13.0, 14.2, 0.0), Vec3::new(0.22, 1.6, 0.22), white, 0.0, false);
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
}

fn emerald_rift_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let stone = c3(mix3([0.56, 0.58, 0.52], th.rock_hi, 0.35), 1.0);
    let stone_d = c3(mix3([0.34, 0.36, 0.33], th.rock, 0.4), 0.95);
    let moss = c3(mix3(th.ground_hi, [0.20, 0.52, 0.26], 0.45), 1.0);
    let emerald = c3(mix3([0.10, 0.86, 0.52], th.neon_a, 0.35), 1.15);
    let emerald_hi = c3([0.62, 1.0, 0.80], 1.0);
    let glow = c3([0.35, 1.0, 0.68], 1.0);
    // ruined stone ring around a giant emerald obelisk
    if let Some(site) = pick_site(track, &[0.42, 0.64, 0.24, 0.82], &[32.0, 40.0, 28.0], 30.0) {
        let mut l = Mesh::new();
        let ring = 11.0f32;
        for k in 0..8u32 {
            let a = k as f32 / 8.0 * TAU_2;
            let c = Vec3::new(a.cos() * ring, 0.0, a.sin() * ring);
            let h = 6.4 + hash(k * 7 + 3) * 2.2;
            l.box_at(c + Vec3::Y * (h * 0.5), Vec3::new(1.5, h * 0.5, 1.0), if k % 2 == 0 { stone } else { stone_d }, 0.0, false);
            l.box_at(c + Vec3::Y * (h + 0.35), Vec3::new(1.8, 0.42, 1.3), moss, 0.0, false);
            if k % 2 == 0 {
                let a1 = (k as f32 + 1.0) / 8.0 * TAU_2;
                let c1 = Vec3::new(a1.cos() * ring, 0.0, a1.sin() * ring);
                tube(&mut l, c + Vec3::Y * (h + 0.9), c1 + Vec3::Y * (h + 0.9), 0.62, 0.62, stone_d, stone, 5, 0.0, 0.0);
            }
        }
        l.box_at(Vec3::new(0.0, 0.9, 0.0), Vec3::new(4.6, 0.9, 4.6), stone_d, 0.0, false);
        l.box_at(Vec3::new(0.0, 2.1, 0.0), Vec3::new(3.4, 0.4, 3.4), moss, 0.0, false);
        for k in 0..5u32 {
            let a = k as f32 / 5.0 * TAU_2 + 0.3;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let h = if k == 0 { 26.0 } else { 9.0 + hash(k * 7 + 1) * 8.0 };
            let r = if k == 0 { 2.8 } else { 0.9 + hash(k * 5 + 2) * 0.9 };
            let base = if k == 0 { Vec3::new(0.0, 2.2, 0.0) } else { dir * (2.6 + hash(k * 3) * 1.4) + Vec3::Y * 1.8 };
            let tip = base + dir * (if k == 0 { 0.0 } else { 1.4 }) + Vec3::Y * h;
            tube(&mut l, base, tip, r, 0.04, emerald, emerald_hi, 6, GLASS_KIND, 0.0);
            tube(
                &mut l,
                base + Vec3::Y * (h * 0.28),
                base + Vec3::Y * (h * 0.31),
                r * 0.80,
                r * 0.78,
                glow,
                glow,
                6,
                1.0,
                0.0,
            );
        }
        l.box_at(Vec3::new(0.0, 2.56, 0.0), Vec3::new(5.8, 0.06, 0.5), glow, 1.0, false);
        l.box_at(Vec3::new(1.8, 2.56, 1.2), Vec3::new(1.6, 0.06, 0.4), glow, 1.0, false);
        l.box_at(Vec3::new(-2.0, 2.56, -1.3), Vec3::new(1.9, 0.06, 0.4), glow, 1.0, false);
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // overgrown stone arch with an emerald keystone
    for (i, &frac) in [0.28f32, 0.72].iter().enumerate() {
        let f = track.frame(track.length * frac);
        if shelf_cap(f.curvature, -1.0) < 3.0 || shelf_cap(f.curvature, 1.0) < 3.0 {
            continue;
        }
        let span = track.half_width + 2.4;
        let mut l = Mesh::new();
        for sx in [-1.0f32, 1.0] {
            tube(&mut l, Vec3::new(sx * span, 0.0, 0.0), Vec3::new(sx * (span + 0.4), 7.6, 0.0), 1.25, 0.85, stone_d, stone, 6, 0.0, 0.05);
            tube(&mut l, Vec3::new(sx * (span + 0.4), 7.6, 0.0), Vec3::new(sx * 3.2, 10.6, 0.0), 0.85, 0.62, stone, moss, 6, 0.0, 0.03);
            for k in 0..3u32 {
                let vx = sx * (span - 0.8 - k as f32 * 0.9);
                tube(
                    &mut l,
                    Vec3::new(vx, 10.6 - k as f32 * 0.2, 0.4),
                    Vec3::new(vx + 0.3, 5.4 + hash(i as u32 * 7 + k) * 1.6, 0.4),
                    0.12,
                    0.05,
                    moss,
                    glow,
                    4,
                    0.0,
                    0.0,
                );
            }
        }
        tube(&mut l, Vec3::new(-3.2, 10.6, 0.0), Vec3::new(3.2, 10.6, 0.0), 0.62, 0.62, stone, moss, 6, 0.0, 0.0);
        tube(&mut l, Vec3::new(0.0, 10.5, 0.0), Vec3::new(0.0, 13.8, 0.0), 0.75, 0.04, emerald, emerald_hi, 6, GLASS_KIND, 0.0);
        put_local(m, &l, &f, 0.0, 0.0);
    }
}

fn polar_storm_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let sea_y = track.sea_level();
    let len = track.length;
    let half = track.half_width;
    let red = c3([0.86, 0.22, 0.16], 1.0);
    let orange = c3([0.95, 0.52, 0.14], 1.0);
    let white = c3([0.92, 0.94, 0.96], 1.0);
    let grey = c3([0.40, 0.44, 0.50], 1.0);
    let dark = c3([0.10, 0.12, 0.16], 1.0);
    let glass = c3([0.55, 0.80, 0.95], 1.0);
    let glow = c3([1.0, 0.86, 0.48], 1.0);
    for (i, &frac) in [0.20f32, 0.48, 0.78].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 26.0 + hash(i * 7 + 2) * 10.0;
        let q = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, q.x, q.z, 22.0) {
            continue;
        }
        let b = Vec3::new(q.x, sea_y, q.z);
        cliff(m, b, 16.0, 10.5, i * 17 + 6, th, true);
        let top = b + Vec3::Y * 9.4;
        let mut l = Mesh::new();
        if i == 0 {
            // main research station: stilted modules, radome, comms mast, snow crawler
            for sx in [-8.0f32, 8.0] {
                for sz in [-4.0f32, 4.0] {
                    tube(&mut l, Vec3::new(sx, 0.0, sz), Vec3::new(sx, 2.6, sz), 0.32, 0.26, grey, grey, 6, 0.0, 0.0);
                }
            }
            l.box_at(Vec3::new(0.0, 5.2, 0.0), Vec3::new(9.8, 2.6, 5.8), orange, 0.0, false);
            l.box_at(Vec3::new(0.0, 5.0, 5.85), Vec3::new(8.0, 0.7, 0.08), glass, GLASS_KIND, false);
            l.box_at(Vec3::new(0.0, 7.95, 0.0), Vec3::new(10.2, 0.25, 6.2), white, 0.0, false);
            l.box_at(Vec3::new(0.0, 3.9, 5.82), Vec3::new(9.85, 0.35, 0.08), red, 0.0, false);
            blob(&mut l, Vec3::new(-4.5, 10.6, 0.0), 3.6, 3.6, 3.6, 7, white, c3([0.84, 0.88, 0.92], 1.0), 0.0, 0.04);
            for k in 0..4 {
                let y = 8.2 + k as f32 * 0.55;
                tube(&mut l, Vec3::new(-4.5, y, 0.0), Vec3::new(-4.5, y + 0.3, 0.0), 3.65, 3.65, grey, grey, 10, 0.0, 0.0);
            }
            tube(&mut l, Vec3::new(6.0, 8.0, 0.0), Vec3::new(6.0, 22.0, 0.0), 0.34, 0.16, grey, white, 6, 0.0, 0.0);
            l.box_at(Vec3::new(6.0, 15.0, 1.6), Vec3::new(1.8, 0.14, 0.5), white, 0.0, false);
            l.box_at(Vec3::new(6.0, 22.4, 0.0), Vec3::new(0.4, 0.4, 0.4), glow, 1.0, false);
            l.box_at(Vec3::new(15.0, 1.4, -4.0), Vec3::new(2.6, 1.0, 4.0), red, 0.0, false);
            l.box_at(Vec3::new(15.0, 2.9, -5.4), Vec3::new(2.2, 0.9, 1.8), white, 0.0, false);
            l.box_at(Vec3::new(15.0, 3.0, -3.55), Vec3::new(1.8, 0.5, 0.08), glass, GLASS_KIND, false);
            for sx in [-2.9f32, 2.9] {
                tube(&mut l, Vec3::new(15.0 + sx, 1.1, -9.0), Vec3::new(15.0 + sx, 1.1, 1.0), 1.05, 1.05, dark, dark, 8, 0.0, 0.0);
            }
        } else {
            // weather outpost: geodesic dome, anemometer mast, Nordic flag
            blob(&mut l, Vec3::new(0.0, 2.2, 0.0), 6.2, 6.2, 6.2, i * 13 + 2, white, c3([0.82, 0.87, 0.93], 1.0), 0.0, 0.08);
            for k in 0..5 {
                let y = 2.4 + k as f32 * 1.9;
                let r = (6.25 - (y - 2.4).abs() * 0.08).max(0.5);
                tube(&mut l, Vec3::new(0.0, y, 0.0), Vec3::new(0.0, y + 0.36, 0.0), r, r - 0.08, grey, grey, 12, 0.0, 0.0);
            }
            l.box_at(Vec3::new(0.0, 1.6, 5.8), Vec3::new(1.2, 1.6, 0.3), red, 0.0, false);
            l.box_at(Vec3::new(0.0, 1.8, 6.12), Vec3::new(0.8, 0.9, 0.06), glass, GLASS_KIND, false);
            tube(&mut l, Vec3::new(6.8, 0.0, 0.0), Vec3::new(6.8, 15.0, 0.0), 0.26, 0.12, grey, grey, 5, 0.0, 0.0);
            for k in 0..3u32 {
                let a = k as f32 * TAU_2 / 3.0;
                let cup = Vec3::new(6.8 + a.cos() * 2.0, 15.4, a.sin() * 2.0);
                tube(&mut l, Vec3::new(6.8, 15.0, 0.0), cup, 0.07, 0.05, white, white, 4, 0.0, 0.0);
                blob(&mut l, cup, 0.32, 0.32, 0.32, k, dark, grey, 0.0, 0.02);
            }
            tube(&mut l, Vec3::new(-1.0, 7.0, 0.0), Vec3::new(-1.0, 19.0, 0.0), 0.16, 0.10, white, white, 5, 0.0, 0.0);
            let flag = Vec3::new(-1.0, 13.0, 0.0);
            l.box_at(flag + Vec3::new(2.2, 0.0, 0.0), Vec3::new(2.2, 1.4, 0.06), red, 0.0, false);
            l.box_at(flag + Vec3::new(2.2, 0.0, 0.02), Vec3::new(0.42, 1.42, 0.08), white, 0.0, false);
            l.box_at(flag + Vec3::new(2.2, 0.0, 0.02), Vec3::new(2.22, 0.42, 0.08), white, 0.0, false);
            l.box_at(flag + Vec3::new(2.2, 0.0, 0.03), Vec3::new(0.24, 1.44, 0.10), c3([0.12, 0.22, 0.55], 1.0), 0.0, false);
            l.box_at(flag + Vec3::new(2.2, 0.0, 0.03), Vec3::new(2.24, 0.24, 0.10), c3([0.12, 0.22, 0.55], 1.0), 0.0, false);
        }
        m.append(&l, &Mat4::from_translation(top), None);
    }
}

fn monza_landmarks(m: &mut Mesh, track: &Track, _th: &Theme) {
    let concrete = c3([0.66, 0.66, 0.62], 1.0);
    let concrete_d = c3([0.44, 0.44, 0.42], 0.95);
    let red = c3([0.82, 0.10, 0.10], 1.0);
    let green = c3([0.10, 0.60, 0.28], 1.0);
    let white = c3([0.94, 0.94, 0.92], 1.0);
    let dark = c3([0.10, 0.10, 0.12], 1.0);
    let check_a = c3([0.95, 0.95, 0.95], 1.0);
    let check_b = c3([0.06, 0.06, 0.07], 1.0);
    let glass = c3([0.16, 0.24, 0.32], 1.0);
    // historic banked oval (Sopraelevata)
    if let Some(site) = pick_site(track, &[0.42, 0.62, 0.24, 0.82], &[30.0, 38.0, 46.0], 34.0) {
        let mut l = Mesh::new();
        let radius = 55.0f32;
        let arc = 1.0f32;
        let segs = 12usize;
        for k in 0..segs {
            let a0 = -arc * 0.5 + arc * k as f32 / segs as f32;
            let a1 = -arc * 0.5 + arc * (k + 1) as f32 / segs as f32;
            let p0 = Vec3::new(a0.sin() * radius, 0.0, a0.cos() * radius - radius);
            let p1 = Vec3::new(a1.sin() * radius, 0.0, a1.cos() * radius - radius);
            let mid = (p0 + p1) * 0.5;
            let yaw = (a0 + a1) * 0.5 - std::f32::consts::FRAC_PI_2;
            let mut slab = Mesh::new();
            slab.box_at(Vec3::ZERO, Vec3::new(3.2, 0.45, 2.85), concrete, 0.0, false);
            for t in 0..4i32 {
                slab.box_at(
                    Vec3::new(2.2 + t as f32 * 0.85, 1.35 + t as f32 * 1.25, 0.0),
                    Vec3::new(0.55, 1.05, 2.85),
                    if t % 2 == 0 { concrete } else { concrete_d },
                    0.0,
                    false,
                );
            }
            slab.box_at(Vec3::new(5.2, 6.1, 0.0), Vec3::new(0.72, 0.15, 2.85), concrete_d, 0.0, false);
            slab.box_at(Vec3::new(5.75, 6.0, 0.0), Vec3::new(0.12, 0.35, 2.85), red, 0.0, false);
            for sz in [-2.2f32, 2.2] {
                slab.box_at(Vec3::new(0.0, -1.9, sz), Vec3::new(0.5, 2.2, 0.5), concrete_d, 0.0, false);
            }
            let mtx = Mat4::from_translation(Vec3::new(mid.x, 0.0, mid.z)) * Mat4::from_rotation_y(yaw);
            l.append(&slab, &mtx, None);
            if k % 2 == 0 {
                let outer = Vec3::new(mid.x, 6.7, mid.z) + Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * 5.4;
                tube(&mut l, outer, outer + Vec3::Y * 3.2, 0.12, 0.08, dark, dark, 5, 0.0, 0.0);
                l.box_at(outer + Vec3::Y * 3.2, Vec3::new(0.55, 0.16, 0.3), c3([1.0, 0.9, 0.6], 1.0), 1.0, false);
            }
        }
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground - 0.4, site.pos.z)), None);
    }
    // historic pit building with tricolor awning and race-control tower
    if let Some(site) = pick_site(track, &[0.20, 0.78, 0.56, 0.36], &[20.0, 26.0, 34.0], 24.0) {
        let mut l = Mesh::new();
        let cream = c3([0.90, 0.86, 0.76], 1.0);
        let roof = c3([0.56, 0.16, 0.14], 1.0);
        l.box_at(Vec3::new(0.0, 2.5, 0.0), Vec3::new(4.0, 2.5, 16.0), cream, 0.0, false);
        l.box_at(Vec3::new(0.0, 5.3, 0.0), Vec3::new(4.6, 0.4, 17.0), roof, 0.0, false);
        let face: f32 = if site.side > 0.0 { -4.05 } else { 4.05 };
        let out = -face.signum();
        for k in 0..7i32 {
            let z = -13.5 + k as f32 * 4.4;
            l.box_at(Vec3::new(face, 2.2, z), Vec3::new(0.08, 1.7, 1.55), dark, 0.0, false);
            l.box_at(Vec3::new(face + out * 0.05, 2.2, z), Vec3::new(0.08, 0.12, 1.5), c3([1.0, 0.86, 0.5], 1.0), 1.0, false);
        }
        let tri = [green, white, red];
        for k in 0..24i32 {
            let col = tri[k.rem_euclid(3) as usize];
            l.box_at(Vec3::new(face + out * 0.3, 5.78, -13.8 + k as f32 * 1.2), Vec3::new(0.35, 0.35, 0.6), col, 0.0, false);
        }
        l.box_at(Vec3::new(0.0, 9.0, -18.5), Vec3::new(2.6, 4.0, 2.6), cream, 0.0, false);
        l.box_at(Vec3::new(0.0, 13.4, -18.5), Vec3::new(3.4, 1.2, 3.4), glass, GLASS_KIND, false);
        l.box_at(Vec3::new(0.0, 14.8, -18.5), Vec3::new(3.9, 0.3, 3.9), roof, 0.0, false);
        l.box_at(Vec3::new(0.0, 16.0, -18.5), Vec3::new(0.12, 1.3, 0.12), dark, 0.0, false);
        l.box_at(Vec3::new(0.0, 17.4, -18.5), Vec3::new(0.4, 0.4, 0.4), red, 1.0, false);
        l.box_at(Vec3::new(face + out * 2.0, 0.7, 12.0), Vec3::new(2.2, 0.7, 2.2), c3([0.88, 0.86, 0.80], 1.0), 0.0, false);
        for k in 0..3i32 {
            let z = 10.0 + k as f32 * 2.0;
            let x = face + out * 2.8;
            tube(&mut l, Vec3::new(x, 0.0, z), Vec3::new(x, 8.6, z), 0.12, 0.1, dark, dark, 5, 0.0, 0.0);
            for yy in 0..4i32 {
                for xx in 0..2i32 {
                    let col = if (xx + yy) % 2 == 0 { check_a } else { check_b };
                    l.box_at(Vec3::new(x + (xx as f32 - 0.5) * 0.45 + out * 0.2, 7.9 - yy as f32 * 0.55, z), Vec3::new(0.22, 0.26, 0.06), col, 0.0, false);
                }
            }
        }
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
}

fn spa_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let white = c3([0.93, 0.93, 0.90], 1.0);
    let red = c3([0.82, 0.12, 0.10], 1.0);
    let blue = c3([0.14, 0.42, 0.68], 1.0);
    let grey = c3([0.52, 0.55, 0.58], 1.0);
    let dark = c3([0.10, 0.11, 0.13], 1.0);
    let water = c3([0.60, 0.84, 0.95], 1.0);
    let foam = c3([0.92, 0.97, 1.0], 1.0);
    let rock = c3(mix3(th.rock, [0.30, 0.33, 0.30], 0.4), 0.95);
    let rock_hi = c3(mix3(th.rock_hi, th.ground_hi, 0.4), 1.0);
    // Eau Rouge: rocky ravine with waterfall and stone bridge
    if let Some(site) = pick_site(track, &[0.40, 0.60, 0.24, 0.82], &[32.0, 40.0, 48.0], 32.0) {
        let mut l = Mesh::new();
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                let seed = ((sx + 1.0) as u32) * 5 + ((sz + 1.0) as u32) * 3 + 11;
                blob(&mut l, Vec3::new(sx * 7.0, 4.0, sz * 9.0), 7.0, 8.0, 6.0, seed, rock, rock_hi, ROCK_KIND, 0.28);
            }
        }
        l.box_at(Vec3::new(0.0, 6.5, -9.0), Vec3::new(2.6, 4.5, 0.5), water, 1.0, false);
        l.box_at(Vec3::new(0.0, 2.2, -8.6), Vec3::new(3.0, 1.2, 1.4), foam, 1.0, false);
        l.box_at(Vec3::new(0.0, 1.1, -6.8), Vec3::new(3.6, 0.35, 2.8), water, 1.0, false);
        l.box_at(Vec3::new(0.0, 11.0, -8.6), Vec3::new(11.0, 0.5, 2.4), grey, 0.0, false);
        l.box_at(Vec3::new(0.0, 11.9, -10.7), Vec3::new(11.0, 0.5, 0.3), grey, 0.0, false);
        l.box_at(Vec3::new(0.0, 11.9, -6.5), Vec3::new(11.0, 0.5, 0.3), grey, 0.0, false);
        for k in -2..=2i32 {
            l.box_at(Vec3::new(k as f32 * 4.6, 6.5, -8.6), Vec3::new(1.2, 3.6, 1.9), rock, 0.0, false);
        }
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // red/white water tower
    if let Some(site) = pick_site(track, &[0.68, 0.30, 0.86, 0.52], &[26.0, 34.0, 42.0], 22.0) {
        let mut l = Mesh::new();
        for k in 0..4u32 {
            let a = k as f32 / 4.0 * TAU_2 + 0.78;
            tube(
                &mut l,
                Vec3::new(a.cos() * 4.4, 0.0, a.sin() * 4.4),
                Vec3::new(a.cos() * 2.2, 15.0, a.sin() * 2.2),
                0.42,
                0.32,
                grey,
                grey,
                6,
                0.0,
                0.0,
            );
            let a1 = (k as f32 + 1.0) / 4.0 * TAU_2 + 0.78;
            tube(
                &mut l,
                Vec3::new(a.cos() * 4.0, 3.0, a.sin() * 4.0),
                Vec3::new(a1.cos() * 3.0, 9.0, a1.sin() * 3.0),
                0.18,
                0.18,
                grey,
                grey,
                5,
                0.0,
                0.0,
            );
        }
        tube(&mut l, Vec3::new(0.0, 14.0, 0.0), Vec3::new(0.0, 20.0, 0.0), 5.6, 6.0, white, white, 14, 0.0, 0.02);
        tube(&mut l, Vec3::new(0.0, 15.6, 0.0), Vec3::new(0.0, 16.4, 0.0), 5.85, 6.02, red, red, 14, 0.0, 0.0);
        tube(&mut l, Vec3::new(0.0, 18.0, 0.0), Vec3::new(0.0, 18.8, 0.0), 5.8, 6.0, red, red, 14, 0.0, 0.0);
        cone(&mut l, Vec3::new(0.0, 20.0, 0.0), 6.2, 3.0, grey, 14);
        l.box_at(Vec3::new(0.0, 23.6, 0.0), Vec3::new(0.12, 1.4, 0.12), dark, 0.0, false);
        l.box_at(Vec3::new(0.0, 8.0, 4.2), Vec3::new(0.35, 8.0, 0.12), grey, 0.0, false);
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // Spa sector boards (blue/white totems) along the forest shelf
    let len = track.length;
    for i in 0..6u32 {
        let s = len * (0.10 + i as f32 * 0.15);
        let f = track.frame(s);
        let extra = 12.0 + hash(i * 7 + 3) * 6.0;
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let Some(gy) = shelf_ground(Look::Forest, &f, s, len, side, extra) else { continue };
        let p = f.pos + f.right * (side * (track.half_width + extra));
        if !clear_of_track(track, p.x, p.z, 5.0) {
            continue;
        }
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.16, 2.0, 0.16), grey, 0.0, false);
        l.box_at(Vec3::new(0.0, 4.0, 0.0), Vec3::new(1.2, 0.8, 0.10), blue, 0.0, false);
        l.box_at(Vec3::new(-0.5, 4.0, 0.04), Vec3::new(0.28, 0.82, 0.12), white, 0.0, false);
        put_local(m, &l, &f, side * (track.half_width + extra), gy - f.pos.y);
    }
}

fn brazil_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let white = c3([0.94, 0.94, 0.92], 1.0);
    let roof_c = c3([0.98, 0.98, 0.96], 1.0);
    let grey = c3([0.58, 0.60, 0.64], 1.0);
    let seat = c3(mix3(th.building[2], [0.36, 0.42, 0.52], 0.4), 1.0);
    let green_f = c3([0.10, 0.62, 0.30], 1.0);
    let yellow_f = c3([0.98, 0.82, 0.16], 1.0);
    let blue_f = c3([0.12, 0.32, 0.68], 1.0);
    let glass = c3([0.14, 0.22, 0.32], 1.0);
    // parabolic grandstand canopy with glass race control
    if let Some(site) = pick_site(track, &[0.42, 0.62, 0.24, 0.82], &[30.0, 38.0, 46.0], 32.0) {
        let mut l = Mesh::new();
        let span = 22.0f32;
        for r in 0..6i32 {
            let x = (r as f32 - 2.5) * 2.2;
            let y = 1.0 + r as f32 * 1.15;
            l.box_at(Vec3::new(x, y * 0.5, 0.0), Vec3::new(1.1, y * 0.5, span), if r % 2 == 0 { seat } else { grey }, 0.0, false);
        }
        l.box_at(Vec3::new(-13.4, 6.0, 0.0), Vec3::new(1.0, 6.0, span + 2.0), white, 0.0, false);
        let ribs = 9usize;
        let curve = |t: f32, z: f32| Vec3::new(-14.0 + 21.0 * t, 15.0 - 7.0 * t * t - 4.0 * t, z);
        for k in 0..=ribs {
            let z = -span + 2.0 * span * k as f32 / ribs as f32;
            for j in 0..8u32 {
                let t0 = j as f32 / 8.0;
                let t1 = (j + 1) as f32 / 8.0;
                tube(&mut l, curve(t0, z), curve(t1, z), 0.26, 0.26, white, roof_c, 5, 0.0, 0.0);
            }
        }
        for k in 0..ribs {
            let z0 = -span + 2.0 * span * k as f32 / ribs as f32;
            let z1 = -span + 2.0 * span * (k + 1) as f32 / ribs as f32;
            for j in 0..8u32 {
                let t0 = j as f32 / 8.0;
                let t1 = (j + 1) as f32 / 8.0;
                let q = |t: f32, z: f32| curve(t, z) + Vec3::Y * 0.3;
                l.quad(q(t0, z0), q(t0, z1), q(t1, z1), q(t1, z0), Vec3::Y, roof_c, 0.0, false);
                l.quad(q(t0, z0), q(t1, z0), q(t1, z1), q(t0, z1), Vec3::NEG_Y, c3([0.82, 0.84, 0.88], 1.0), 0.0, false);
            }
        }
        for k in 0..=4i32 {
            let z = -span + 4.0 + k as f32 * (span * 2.0 - 8.0) / 4.0;
            tube(&mut l, Vec3::new(6.2, 0.0, z), Vec3::new(6.6, 9.8, z), 0.42, 0.34, white, grey, 6, 0.0, 0.0);
        }
        l.box_at(Vec3::new(-6.0, 14.6, 0.0), Vec3::new(3.2, 1.8, 4.4), glass, GLASS_KIND, false);
        l.box_at(Vec3::new(-6.0, 16.6, 0.0), Vec3::new(3.6, 0.25, 4.8), white, 0.0, false);
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // giant Brazilian flag on a tall mast
    if let Some(site) = pick_site(track, &[0.66, 0.28, 0.84, 0.52], &[26.0, 34.0, 42.0], 22.0) {
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 0.6, 0.0), Vec3::new(3.2, 0.6, 3.2), grey, 0.0, false);
        tube(&mut l, Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.0, 42.0, 0.0), 0.45, 0.22, grey, white, 8, 0.0, 0.0);
        l.box_at(Vec3::new(0.0, 42.4, 0.0), Vec3::new(0.42, 0.42, 0.42), yellow_f, 1.0, false);
        let top = 39.5f32;
        let (fw, fh) = (12.0f32, 8.0f32);
        let y_bot = top - fh;
        let x0 = 0.3f32;
        let wave = |x: f32| (x * 0.55).sin() * 0.9 * (x / fw);
        let segs = 10usize;
        for k in 0..segs {
            let xa = x0 + fw * k as f32 / segs as f32;
            let xb = x0 + fw * (k + 1) as f32 / segs as f32;
            let (za, zb) = (wave(xa), wave(xb));
            l.quad(
                Vec3::new(xa, y_bot, za),
                Vec3::new(xb, y_bot, zb),
                Vec3::new(xb, top, zb),
                Vec3::new(xa, top, za),
                Vec3::Z,
                green_f,
                0.0,
                false,
            );
            l.quad(
                Vec3::new(xb, y_bot, zb),
                Vec3::new(xa, y_bot, za),
                Vec3::new(xa, top, za),
                Vec3::new(xb, top, zb),
                Vec3::NEG_Z,
                green_f,
                0.0,
                false,
            );
        }
        let cx = x0 + fw * 0.5;
        let cy = y_bot + fh * 0.5;
        let cz = wave(cx) + 0.12;
        let rx = fw * 0.36;
        let ry = fh * 0.36;
        let p = |dx: f32, dy: f32| Vec3::new(cx + dx, cy + dy, cz + 0.03);
        l.quad(p(0.0, -ry), p(rx, 0.0), p(0.0, ry), p(-rx, 0.0), Vec3::Z, yellow_f, 0.0, false);
        l.quad(p(0.0, -ry), p(-rx, 0.0), p(0.0, ry), p(rx, 0.0), Vec3::NEG_Z, yellow_f, 0.0, false);
        let rdisc = fh * 0.17;
        for face in [1.0f32, -1.0] {
            let zc = cz + 0.06 * face;
            let c = Vec3::new(cx, cy, zc);
            for i in 0..12 {
                let a0 = i as f32 / 12.0 * TAU_2;
                let a1 = (i + 1) as f32 / 12.0 * TAU_2;
                let q0 = Vec3::new(cx + a0.cos() * rdisc, cy + a0.sin() * rdisc, zc);
                let q1 = Vec3::new(cx + a1.cos() * rdisc, cy + a1.sin() * rdisc, zc);
                if face > 0.0 {
                    l.tri(c, q0, q1, Vec3::Z, blue_f, 0.0, false);
                } else {
                    l.tri(c, q1, q0, Vec3::NEG_Z, blue_f, 0.0, false);
                }
            }
        }
        l.box_at(Vec3::new(cx, cy + 0.2, cz + 0.08), Vec3::new(rdisc * 0.7, 0.16, 0.03), white, 0.0, false);
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // palm clusters along the plateau shelf
    let len = track.length;
    for i in 0..5u32 {
        let s = len * (0.12 + i as f32 * 0.17);
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 10.0 + hash(i * 7 + 2) * 6.0;
        let Some(gy) = shelf_ground(Look::Hills, &f, s, len, side, extra) else { continue };
        let p = f.pos + f.right * (side * (track.half_width + extra));
        if !clear_of_track(track, p.x, p.z, 4.0) {
            continue;
        }
        palm(m, Vec3::new(p.x, gy - 0.1, p.z), 7.5 + hash(i * 3 + 1) * 3.0, i * 17 + 5, th);
    }
}

fn styria_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let len = track.length;
    let half = track.half_width;
    let bull_red = c3([0.86, 0.10, 0.12], 1.0);
    let bull_dark = c3([0.42, 0.04, 0.06], 1.0);
    let silver = c3([0.80, 0.83, 0.88], 1.0);
    let gold = c3([0.98, 0.82, 0.25], 1.0);
    let rock = c3(mix3(th.rock, [0.30, 0.32, 0.36], 0.4), 0.95);
    let snow = c3([0.92, 0.95, 1.0], 1.0);
    let dark = c3([0.10, 0.11, 0.14], 1.0);
    for (i, &frac) in [0.34f32, 0.62, 0.84].iter().enumerate() {
        let i = i as u32;
        let s = len * frac;
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { 1.0 } else { -1.0 });
        let extra = 25.0 + hash(i * 7 + 2) * 10.0;
        let q = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, q.x, q.z, 20.0) {
            continue;
        }
        let b = Vec3::new(q.x, f.pos.y + 0.5, q.z);
        blob(m, b - Vec3::Y * 7.0, 16.0, 8.0, 15.0, i * 13 + 4, rock, snow, ROCK_KIND, 0.26);
        let mut l = Mesh::new();
        if i == 0 {
            // charging red bull sculpture on a plinth
            l.box_at(Vec3::new(0.0, 1.4, 0.0), Vec3::new(8.0, 1.4, 10.5), silver, 0.0, false);
            l.box_at(Vec3::new(0.0, 2.9, 0.0), Vec3::new(6.6, 0.25, 9.0), gold, 0.0, false);
            let by = 6.8f32;
            blob(&mut l, Vec3::new(-1.0, by, -1.0), 6.6, 3.6, 3.6, 7, bull_dark, bull_red, 0.0, 0.10);
            blob(&mut l, Vec3::new(3.2, by + 0.9, -0.6), 4.0, 4.0, 3.4, 11, bull_dark, bull_red, 0.0, 0.10);
            blob(&mut l, Vec3::new(8.2, by - 0.4, -0.2), 3.0, 2.4, 2.4, 13, bull_dark, bull_red, 0.0, 0.10);
            blob(&mut l, Vec3::new(10.8, by - 1.2, -0.2), 1.6, 1.3, 1.5, 17, bull_dark, bull_red, 0.0, 0.08);
            for sz in [-1.0f32, 1.0] {
                let h0 = Vec3::new(8.6, by + 1.5, sz * 1.6);
                let h1 = Vec3::new(9.4, by + 3.2, sz * 3.2);
                let h2 = Vec3::new(11.4, by + 3.5, sz * 2.6);
                tube(&mut l, h0, h1, 0.55, 0.42, silver, silver, 6, 0.0, 0.0);
                tube(&mut l, h1, h2, 0.42, 0.06, silver, snow, 6, 0.0, 0.0);
                cone(&mut l, Vec3::new(8.0, by + 1.4, sz * 2.6), 0.7, 1.4, bull_dark, 4);
                l.box_at(Vec3::new(10.0, by - 0.2, sz * 1.55), Vec3::new(0.28, 0.22, 0.12), dark, 0.0, false);
                tube(&mut l, Vec3::new(4.6, by - 2.4, sz * 2.2), Vec3::new(6.4, 2.8, sz * 2.4), 0.85, 0.58, bull_red, bull_dark, 6, 0.0, 0.0);
                l.box_at(Vec3::new(6.6, 2.9, sz * 2.4), Vec3::new(0.95, 0.45, 0.75), dark, 0.0, false);
                tube(&mut l, Vec3::new(-5.0, by - 2.2, sz * 2.2), Vec3::new(-7.4, 2.8, sz * 2.4), 0.95, 0.60, bull_red, bull_dark, 6, 0.0, 0.0);
                l.box_at(Vec3::new(-7.6, 2.9, sz * 2.4), Vec3::new(0.95, 0.45, 0.75), dark, 0.0, false);
            }
            tube(&mut l, Vec3::new(-7.2, by + 0.6, 0.0), Vec3::new(-9.8, by + 4.2, 0.3), 0.42, 0.18, bull_dark, bull_red, 5, 0.0, 0.0);
            tube(&mut l, Vec3::new(-9.8, by + 4.2, 0.3), Vec3::new(-8.6, by + 6.0, 0.6), 0.18, 0.24, bull_red, bull_red, 5, 0.0, 0.0);
            m.append(&l, &(Mat4::from_translation(b) * Mat4::from_rotation_y(-0.5)), None);
        } else if i == 1 {
            // giant red ring landmark
            let ring_c = Vec3::new(0.0, 14.5, 0.0);
            let rr = 11.0f32;
            for k in 0..24usize {
                let a0 = k as f32 / 24.0 * TAU_2;
                let a1 = (k + 1) as f32 / 24.0 * TAU_2;
                let p0 = ring_c + Vec3::new(0.0, a0.sin() * rr, a0.cos() * rr);
                let p1 = ring_c + Vec3::new(0.0, a1.sin() * rr, a1.cos() * rr);
                tube(&mut l, p0, p1, 1.35, 1.35, bull_dark, bull_red, 6, 0.0, 0.0);
                let r2 = rr - 1.45;
                let q0 = ring_c + Vec3::new(0.0, a0.sin() * r2, a0.cos() * r2);
                let q1 = ring_c + Vec3::new(0.0, a1.sin() * r2, a1.cos() * r2);
                tube(&mut l, q0, q1, 0.32, 0.32, silver, snow, 5, 0.0, 0.0);
            }
            for sx in [-1.0f32, 1.0] {
                tube(&mut l, Vec3::new(sx * 2.4, 0.0, 0.0), ring_c + Vec3::new(sx * 2.4, -2.0, 0.0), 0.9, 0.7, silver, silver, 6, 0.0, 0.0);
                l.box_at(Vec3::new(sx * 4.0, 0.6, 0.0), Vec3::new(2.8, 0.6, 4.2), dark, 0.0, false);
            }
            m.append(&l, &(Mat4::from_translation(b) * Mat4::from_rotation_y(0.6)), None);
        } else {
            // alpine grandstand with steel roof and floodlights
            l.box_at(Vec3::new(0.0, 2.0, 0.0), Vec3::new(9.0, 2.0, 12.0), rock, 0.0, false);
            for r in 0..4i32 {
                l.box_at(Vec3::new(-6.0 + r as f32 * 1.1, 4.6 + r as f32 * 1.1, 0.0), Vec3::new(0.55, 0.55, 11.5), if r % 2 == 0 { silver } else { dark }, 0.0, false);
            }
            l.box_at(Vec3::new(-7.0, 6.0, 0.0), Vec3::new(0.4, 6.0, 12.0), c3([0.46, 0.30, 0.16], 1.0), 0.0, false);
            for k in 0..3i32 {
                let z = -8.0 + k as f32 * 8.0;
                tube(&mut l, Vec3::new(10.5, 0.0, z), Vec3::new(10.5, 14.0, z), 0.36, 0.24, silver, silver, 6, 0.0, 0.0);
                l.box_at(Vec3::new(10.0, 14.2, z), Vec3::new(1.4, 0.35, 2.2), snow, 0.0, false);
                l.box_at(Vec3::new(10.0, 14.0, z), Vec3::new(1.0, 0.14, 1.8), c3([1.0, 0.92, 0.7], 1.0), 1.0, false);
            }
            m.append(&l, &Mat4::from_translation(b), None);
        }
    }
    // slalom flags along the snow verge
    for i in 0..6u32 {
        let s = len * (0.10 + i as f32 * 0.15);
        let f = track.frame(s);
        let side = outer_side(&f, if i % 2 == 0 { -1.0 } else { 1.0 });
        let extra = 9.0;
        let p = f.pos + f.right * (side * (half + extra));
        if !clear_of_track(track, p.x, p.z, 4.0) {
            continue;
        }
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 1.3, 0.0), Vec3::new(0.10, 1.3, 0.10), silver, 0.0, false);
        l.box_at(Vec3::new(0.0, 2.1, 0.0), Vec3::new(0.75, 0.5, 0.06), if i % 2 == 0 { bull_red } else { snow }, 0.0, false);
        put_local(m, &l, &f, side * (half + extra), -1.2);
    }
}

fn zandvoort_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    let half = track.half_width;
    let len = track.length;
    let wood = c3(mix3(th.rock, [0.58, 0.40, 0.24], 0.6), 1.05);
    let wood_d = c3(mix3(th.rock, [0.36, 0.24, 0.14], 0.55), 0.95);
    let white = c3([0.93, 0.93, 0.90], 1.0);
    let roof = c3(mix3(th.accent, [0.20, 0.34, 0.62], 0.55), 1.0);
    let orange = c3([0.95, 0.48, 0.14], 1.0);
    let blue = c3([0.16, 0.44, 0.72], 1.0);
    let dark = c3([0.10, 0.11, 0.14], 1.0);
    let steel = c3([0.68, 0.70, 0.74], 1.0);
    let sail_cloth = c3([0.92, 0.88, 0.78], 1.0);
    // Dutch windmill: octagonal tower, gallery, thatched cap, four lattice sails
    if let Some(site) = pick_site(track, &[0.42, 0.62, 0.24, 0.82], &[28.0, 36.0, 44.0], 26.0) {
        let mut l = Mesh::new();
        tube(&mut l, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 5.0, 0.0), 5.6, 4.7, wood_d, white, 8, 0.0, 0.01);
        tube(&mut l, Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, 17.0, 0.0), 4.7, 3.3, white, c3([0.86, 0.84, 0.76], 1.0), 8, 0.0, 0.02);
        tube(&mut l, Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, 5.5, 0.0), 6.4, 6.0, wood, wood_d, 12, 0.0, 0.0);
        for k in 0..10u32 {
            let a = k as f32 / 10.0 * TAU_2;
            tube(
                &mut l,
                Vec3::new(a.cos() * 6.0, 5.5, a.sin() * 6.0),
                Vec3::new(a.cos() * 6.0, 6.7, a.sin() * 6.0),
                0.10,
                0.08,
                wood_d,
                wood_d,
                4,
                0.0,
                0.0,
            );
        }
        cone(&mut l, Vec3::new(0.0, 17.0, 0.0), 4.0, 5.2, c3([0.30, 0.22, 0.14], 1.0), 8);
        l.box_at(Vec3::new(0.0, 22.6, 0.0), Vec3::new(0.22, 0.8, 0.22), dark, 0.0, false);
        l.box_at(Vec3::new(5.55, 1.6, 0.0), Vec3::new(0.12, 1.6, 1.1), dark, 0.0, false);
        l.box_at(Vec3::new(4.05, 11.0, 0.0), Vec3::new(0.10, 1.0, 0.65), blue, 0.2, false);
        l.box_at(Vec3::new(0.0, 11.0, 4.05), Vec3::new(0.65, 1.0, 0.10), blue, 0.2, false);
        let hub = Vec3::new(4.4, 19.0, 0.0);
        l.box_at(hub, Vec3::new(0.7, 0.5, 0.5), dark, 0.0, false);
        for k in 0..4u32 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.42;
            let dir = Vec3::new(0.0, a.cos(), a.sin());
            let sidev = Vec3::new(0.0, -a.sin(), a.cos());
            tube(&mut l, hub, hub + dir * 11.5, 0.26, 0.16, wood_d, wood, 5, 0.0, 0.0);
            tube(&mut l, hub + dir * 3.0 + sidev * 1.7, hub + dir * 11.0 + sidev * 1.7, 0.10, 0.08, wood, wood_d, 4, 0.0, 0.0);
            for j in 0..8u32 {
                let t = 2.9 + j as f32 * 1.1;
                let p0 = hub + dir * t;
                tube(&mut l, p0, p0 + sidev * 1.7, 0.06, 0.06, wood_d, wood, 4, 0.0, 0.0);
            }
            let q0 = hub + dir * 2.8 + sidev * 0.15;
            let q1 = hub + dir * 8.2 + sidev * 0.15;
            let q2 = hub + dir * 8.2 + sidev * 1.62;
            let q3 = hub + dir * 2.8 + sidev * 1.62;
            l.quad(q0, q1, q2, q3, Vec3::X, sail_cloth, 0.0, false);
            l.quad(q0, q3, q2, q1, Vec3::NEG_X, sail_cloth, 0.0, false);
        }
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // beach pavilion with striped awning, surf rack and pennant
    if let Some(site) = pick_site(track, &[0.70, 0.30, 0.86, 0.54], &[20.0, 28.0, 36.0], 20.0) {
        let mut l = Mesh::new();
        l.box_at(Vec3::new(0.0, 0.45, 0.0), Vec3::new(8.5, 0.45, 6.5), wood, 0.0, false);
        for sx in [-8.0f32, 0.0, 8.0] {
            for sz in [-6.0f32, 6.0] {
                l.box_at(Vec3::new(sx, -0.4, sz), Vec3::new(0.24, 0.8, 0.24), wood_d, 0.0, false);
            }
        }
        l.box_at(Vec3::new(-1.5, 2.4, -1.0), Vec3::new(4.6, 1.7, 3.6), white, 0.0, false);
        gable_roof(&mut l, -1.5, -1.0, 10.6, 8.2, 4.1, 2.2, roof, 0.0);
        for k in 0..6i32 {
            let x = -6.2 + k as f32 * 1.45;
            l.box_at(Vec3::new(x, 4.15, 3.15), Vec3::new(0.72, 0.14, 0.55), if k % 2 == 0 { orange } else { white }, 0.0, false);
        }
        l.box_at(Vec3::new(3.5, 2.3, -0.5), Vec3::new(0.08, 1.4, 2.2), c3([0.10, 0.16, 0.22], 1.0), 0.0, false);
        for k in 0..3i32 {
            l.box_at(
                Vec3::new(3.42, 2.1, -2.0 + k as f32 * 1.5),
                Vec3::new(0.10, 1.0, 0.55),
                if k % 2 == 0 { blue } else { orange },
                0.0,
                false,
            );
        }
        let board_cols = [orange, blue, c3([0.94, 0.84, 0.38], 1.0)];
        for k in 0..3usize {
            soft_box(&mut l, Vec3::new(5.5 + k as f32 * 0.55, 1.9, 3.4), Vec3::new(0.20, 1.35, 0.07), board_cols[k]);
        }
        tube(&mut l, Vec3::new(0.0, 0.9, 5.4), Vec3::new(0.0, 10.5, 5.4), 0.12, 0.08, steel, steel, 5, 0.0, 0.0);
        l.box_at(Vec3::new(1.35, 9.7, 5.4), Vec3::new(1.35, 0.55, 0.04), orange, 0.0, false);
        l.box_at(Vec3::new(2.45, 9.7, 5.4), Vec3::new(0.5, 0.32, 0.04), orange, 0.0, false);
        m.append(&l, &Mat4::from_translation(Vec3::new(site.pos.x, site.ground, site.pos.z)), None);
    }
    // dune fences with marram grass along the seaward shelf
    for i in 0..14u32 {
        let s = len * (0.06 + i as f32 * 0.066);
        let f = track.frame(s);
        let extra = 7.4;
        let Some(gy) = shelf_ground(Look::Coast, &f, s, len, -1.0, extra) else { continue };
        let mut l = Mesh::new();
        for k in 0..4u32 {
            let z = (k as f32 - 1.5) * 2.6;
            l.box_at(Vec3::new(0.0, 0.55, z), Vec3::new(0.09, 0.7, 0.09), wood_d, 0.0, false);
        }
        for yy in [0.35f32, 0.8] {
            l.box_at(Vec3::new(0.0, yy, 0.0), Vec3::new(0.06, 0.06, 4.4), wood, 0.0, false);
        }
        for k in 0..2u32 {
            let z = if k == 0 { -2.0 } else { 2.2 };
            soft_box(
                &mut l,
                Vec3::new(0.3, 0.9, z),
                Vec3::new(0.45, 0.55, 0.30),
                c3(mix3(th.ground_hi, [0.52, 0.58, 0.28], 0.5), 1.0),
            );
        }
        put_local(m, &l, &f, -(half + extra), gy - f.pos.y);
    }
}

/// Map-specific landmark set (one distinct silhouette per track id).
fn map_landmarks(m: &mut Mesh, track: &Track, th: &Theme) {
    match track.id {
        0 => sunset_pier(m, track, th),
        1 => neon_canyon_landmarks(m, track, th),
        2 => ice_pass_landmarks(m, track, th),
        3 => coral_reef_landmarks(m, track, th),
        4 => obsidian_dunes_landmarks(m, track, th),
        5 => storm_cape_landmarks(m, track, th),
        6 => amethyst_landmarks(m, track, th),
        7 => ceres_harbor_landmarks(m, track, th),
        8 => silicon_hills_landmarks(m, track, th),
        9 => emerald_rift_landmarks(m, track, th),
        10 => polar_storm_landmarks(m, track, th),
        11 => alps_chalets(m, track, th),
        12 => {
            if let Some(site) = pick_site(track, &[0.42, 0.64, 0.22, 0.82], &[38.0, 30.0, 46.0], 34.0) {
                let base = Vec3::new(site.pos.x, site.ground, site.pos.z);
                sagrada(m, base, th);
            }
            barcelona_props(m, track, th);
        }
        13 => {
            great_wall(m, track, th);
            china_statues(m, track, th);
        }
        14 => dubai_towers(m, track, th),
        15 => guiana_landmarks(m, track, th),
        16 => iceland_landmarks(m, track, th),
        17 => london_landmarks(m, track, th),
        18 => monaco_landmarks(m, track, th),
        19 => nevada_landmarks(m, track, th),
        20 => {
            san_diego_carrier(m, track);
            san_diego_bridge(m, track, th);
        }
        21 => venice_landmarks(m, track, th),
        22 => tokyo_landmarks(m, track, th),
        23 => monza_landmarks(m, track, th),
        24 => spa_landmarks(m, track, th),
        25 => brazil_landmarks(m, track, th),
        26 => styria_landmarks(m, track, th),
        27 => zandvoort_landmarks(m, track, th),
        _ => {}
    }
}

fn landmarks(m: &mut Mesh, track: &Track, th: &Theme, look: Look, len: f32) {
    grandstand(m, track, th, look);
    chevrons(m, track, th, look);
    map_landmarks(m, track, th);
    let _ = len;
}

/// Builds the static world for a track following its theme / biome.
pub fn build_world(track: &Track) -> Mesh {
    let mut m = Mesh::new();
    let th = &track.theme;
    let look = look_of(th);
    let half = track.half_width;
    let len = track.length;
    let sea_y = track.sea_level();
    let road_col = rgba(0.09, 0.085, 0.12, 1.0);
    // Coarse centreline samples used to keep far scenery clear of every track leg.
    let cl: Vec<(f32, f32)> = (0..160)
        .map(|i| {
            let p = track.center(i as f32 / 160.0 * len);
            (p.x, p.z)
        })
        .collect();
    let clear_of_track = |x: f32, z: f32, margin: f32| -> bool {
        cl.iter().all(|&(px, pz)| {
            let dx = px - x;
            let dz = pz - z;
            dx * dx + dz * dz > margin * margin
        })
    };

    // ---- sea plane (kind -2): covers the whole loop with a wide horizon margin
    {
        let y = sea_y;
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
        let rows = (len / 1.0).round().max(8.0) as usize;
        let step = len / rows as f32;
        let cols = 4usize;
        let n_rows = rows + 1;
        let base = m.verts.len() as u32;
        for row in 0..n_rows {
            let s = row as f32 * step;
            let f = track.frame(s);
            for col in 0..=cols {
                let t = col as f32 / cols as f32 * 2.0 - 1.0;
                let d = t * half;
                let p = f.pos + f.right * d + f.up * ROAD_SURFACE_LIFT;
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
    let (left_shelf, right_shelf) = shelf_sides(look);
    {
        let rows = (len / 2.5).round().max(8.0) as usize;
        let step = len / rows as f32;
        let n_rows = rows + 1;
        let cityish = matches!(look, Look::Coast | Look::City | Look::Harbor);
        let shallow = look == Look::Coral;
        for side in [-1.0f32, 1.0] {
            let shelf = if side < 0.0 { left_shelf } else { right_shelf };
            let prof = if shelf { shelf_profile(half, th, cityish, look) } else { natural_profile(half, th, shallow) };
            let rw = prof.len();
            let max_extra = (prof.last().unwrap().0 - half).max(1.0);
            let mut pos = Vec::with_capacity(n_rows * rw);
            let mut col = Vec::with_capacity(n_rows * rw);
            for row in 0..n_rows {
                let s = row as f32 * step;
                let f = track.frame(s);
                let cap = shelf_cap(f.curvature, side);
                let cap_extra = cap.clamp(0.0, max_extra);
                for (off, drop, c) in &prof {
                    let extra_raw = off - half;
                    // Deepest profile row lands below the water plane regardless of road elevation.
                    let sea_rel = sea_y - 0.5 - f.pos.y;
                    let deep_row = *drop <= -5.5;
                    let drop = if deep_row { sea_rel.min(*drop) } else { *drop };
                    let (extra, h) = if extra_raw <= cap {
                        let roll = if shelf { terrain_roll(look, extra_raw, s, len) } else { 0.0 };
                        (extra_raw, drop + roll)
                    } else {
                        // Inner side of a tight corner: fold the rest of the profile into a
                        // vertical retaining wall down to the sea plane instead of overlapping.
                        let y0 = if shelf { shelf_base(look, cap_extra) } else { natural_drop(cap_extra, shallow) };
                        let t = ((extra_raw - cap) / (max_extra - cap).max(0.05)).clamp(0.0, 1.0);
                        let roll = if shelf { terrain_roll(look, cap_extra, s, len) * (1.0 - t) } else { 0.0 };
                        (cap_extra, y0 + (sea_y - 0.4 - f.pos.y - y0) * t * t + roll)
                    };
                    let edge = extra_raw >= max_extra - 0.01;
                    let h = if edge { sea_y - 0.5 - f.pos.y } else if deep_row { h.min(sea_rel) } else { h };
                    let p = f.pos + f.right * (side * (half + extra)) + f.up * h;
                    pos.push(p);
                    let tint = 0.94 + 0.12 * hash(row as u32 * 131 + (extra_raw * 10.0) as u32 * 7 + if side < 0.0 { 1 } else { 2 });
                    col.push([c[0] * tint, c[1] * tint, c[2] * tint, 1.0]);
                }
            }
            emit_grid(&mut m, &pos, &col, n_rows, rw, TERRAIN_KIND);
        }
    }

    // ---- steel double-beam guardrails with posts and reflectors
    {
        let rail_col = rgba(0.30, 0.295, 0.28, 1.0);
        let rail_low = rgba(0.22, 0.22, 0.21, 1.0);
        let post_col = rgba(0.105, 0.10, 0.095, 1.0);
        let refl = rgba(1.0, 0.80, 0.46, 1.0);
        let led = th.night > 0.35;
        let led_col = c3(mix3(th.accent, th.neon_a, 0.45), 1.05);
        let n = (len / 3.0).round().max(4.0) as usize;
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
                let th_v = inward * 0.16;
                // two beams: road-facing + top faces only (back face is never seen from the road)
                for (y0, y1, col, depth) in [(0.44f32, 0.72f32, rail_col, 0.16f32), (0.20, 0.31, rail_low, 0.10)] {
                    let t0 = b0 + Vec3::Y * y0;
                    let t1 = b1 + Vec3::Y * y0;
                    let u0 = b0 + Vec3::Y * y1;
                    let u1 = b1 + Vec3::Y * y1;
                    let tv = th_v * (depth / 0.16);
                    m.quad(t0, t1, u1, u0, inward, col, 0.0, false);
                    m.quad(u0, u1, u1 - tv, u0 - tv, Vec3::Y, col, 0.0, false);
                }
                if led {
                    // emissive LED strip along the top of the upper beam (night themes).
                    // uv.x = arc-length s so the travelling glint runs along the rail.
                    let (la, lb) = (0.02f32, 0.14f32);
                    let y = 0.726;
                    m.quad_uv(
                        b0 + Vec3::Y * y - inward * la,
                        b1 + Vec3::Y * y - inward * la,
                        b1 + Vec3::Y * y - inward * lb,
                        b0 + Vec3::Y * y - inward * lb,
                        Vec3::Y,
                        led_col,
                        2.0, // > 1: LED strip, gets travelling glint in fs_world
                        [[s0, 0.0], [s1, 0.0], [s1, 0.0], [s0, 0.0]],
                    );
                }
                if i % 2 == 0 {
                    let tan = f0.tangent;
                    // post + reflector as single road-facing quads (culling is off)
                    let pc = b0 + Vec3::Y * 0.36 - inward * 0.08;
                    let (pw, ph) = (0.07f32, 0.38f32);
                    m.quad(
                        pc - tan * pw - Vec3::Y * ph,
                        pc + tan * pw - Vec3::Y * ph,
                        pc + tan * pw + Vec3::Y * ph,
                        pc - tan * pw + Vec3::Y * ph,
                        inward,
                        post_col,
                        0.0,
                        false,
                    );
                    let rc = b0 + Vec3::Y * 0.58 + inward * 0.02;
                    let (rw, rh) = (0.11f32, 0.045f32);
                    m.quad(
                        rc - tan * rw - Vec3::Y * rh,
                        rc + tan * rw - Vec3::Y * rh,
                        rc + tan * rw + Vec3::Y * rh,
                        rc - tan * rw + Vec3::Y * rh,
                        inward,
                        refl,
                        1.0,
                        false,
                    );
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
                let base = Vec3::new(p.x, sea_y, p.z);
                if clear_of_track(p.x, p.z, r + 11.0) {
                    cliff(&mut m, base, r, h, i * 19 + 5, th, snowy);
                    if hash(i * 17 + 3) > 0.45 {
                        let d2 = d + r * 1.5 + 2.0;
                        let p2 = f.pos + f.right * d2 - f.tangent * 3.0;
                        if clear_of_track(p2.x, p2.z, r * 0.75 + 9.0) {
                            let base2 = Vec3::new(p2.x, sea_y, p2.z);
                            cliff(&mut m, base2, r * 0.65, h * 0.6, i * 23 + 9, th, snowy);
                        }
                    }
                    if h > 9.0 && hash(i * 29 + 4) > 0.3 {
                        let pc = Vec3::new(base.x, sea_y + h * 0.92, base.z);
                        match look {
                            Look::Coast | Look::Coral | Look::Harbor => palm(&mut m, pc, 4.4 + hash(i * 3 + 7) * 1.8, i * 31 + 2, th),
                            Look::Snow | Look::Polar | Look::Storm => pine(&mut m, pc, 4.5 + hash(i * 3 + 7) * 2.0, i * 31 + 2, th, snowy),
                            Look::Crystal => crystal(&mut m, pc, 2.6 + hash(i * 3 + 7) * 1.2, i * 31 + 2, th),
                            _ => {}
                        }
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
        let step_nom = if look == Look::Harbor { 34.0 } else { 19.0 } * if look == Look::Coral { 0.85 } else { 1.0 };
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        let shallow = look == Look::Coral;
        for i in 0..count {
            let s = i as f32 * step + (hash(i * 7 + 1) - 0.5) * 8.0;
            let f = track.frame(s);
            let extra = right_off + hash(i * 13 + 5) * 3.4;
            if extra > shelf_cap(f.curvature, 1.0) - 0.8 {
                continue;
            }
            let d = half + extra;
            let gy = if right_shelf { shelf_height(look, extra, s, len) - 0.04 } else { natural_drop(extra, shallow) - 0.05 };
            let base = f.pos + f.right * d + Vec3::Y * gy;
            let h = 5.8 + hash(i * 3 + 2) * 2.8;
            palm(&mut m, base, h, i * 17 + 3, th);
            if hash(i * 37 + 9) > 0.58 {
                let base2 = base + f.tangent * 1.6 + f.right * 0.9 + Vec3::Y * (-0.1);
                palm(&mut m, base2, 3.8 + hash(i * 5 + 2) * 1.6, i * 41 + 7, th);
            }
        }
        // left side: promenade on coast / harbor shelf, natural shore on coral
        let step2_nom = if look == Look::Harbor { 42.0 } else if look == Look::Coral { 22.0 } else { 26.0 };
        let count2 = (len / step2_nom).round().max(1.0) as u32;
        let step2 = len / count2 as f32;
        for i in 0..count2 {
            let s = i as f32 * step2 + (hash(i * 19 + 3) - 0.5) * 10.0;
            let f = track.frame(s);
            let extra = if look == Look::Coral { 5.2 + hash(i * 11 + 7) * 3.0 } else if look == Look::Harbor { 6.0 + hash(i * 11 + 7) * 3.0 } else { 5.8 + hash(i * 11 + 7) * 2.8 };
            if extra > shelf_cap(f.curvature, -1.0) - 0.8 {
                continue;
            }
            let gy = if left_shelf { shelf_height(look, extra, s, len) - 0.04 } else { natural_drop(extra, shallow) - 0.05 };
            let d = -(half + extra);
            let base = f.pos + f.right * d + Vec3::Y * gy;
            let h = 4.6 + hash(i * 5 + 4) * 2.3;
            palm(&mut m, base, h, i * 23 + 11, th);
        }
    }

    // ---- coral reef clusters (Coral lagoon shallows)
    if look == Look::Coral {
        let step_nom = 11.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step + (hash(i * 7 + 2) - 0.5) * 6.0;
            let f = track.frame(s);
            let extra = 5.5 + hash(i * 11 + 5) * 7.0;
            if extra > shelf_cap(f.curvature, 1.0) - 0.6 {
                continue;
            }
            let p = f.pos + f.right * (half + extra);
            let base = Vec3::new(p.x, natural_drop(extra, true) - 0.22, p.z);
            let sc = 1.3 + hash(i * 13 + 3) * 1.6;
            coral(&mut m, base, sc, i * 19 + 1, th);
            if hash(i * 17 + 7) > 0.5 {
                let extra2 = extra + 3.4;
                if extra2 < shelf_cap(f.curvature, 1.0) - 0.6 {
                    let p2 = f.pos + f.right * (half + extra2) - f.tangent * 2.0;
                    coral(&mut m, Vec3::new(p2.x, natural_drop(extra2, true) - 0.22, p2.z), sc * 0.7, i * 23 + 5, th);
                }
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
        let step_nom = 16.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            let shelf = if side < 0.0 { left_shelf } else { right_shelf };
            for i in 0..count {
                if hash(i * 29 + if side < 0.0 { 1 } else { 2 }) > pine_density * 0.86 + 0.1 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 7 + 3) - 0.5) * 10.0;
                let f = track.frame(s);
                let (off, y, h): (f32, f32, f32) = if shelf {
                    let extra = 5.0 + hash(i * 13 + 5 + (side > 0.0) as u32) * 30.0;
                    if extra > shelf_cap(f.curvature, side) - 1.2 {
                        continue;
                    }
                    (half + extra, shelf_height(look, extra, s, len) - 0.06, 6.5 + hash(i * 3 + 2) * 5.5)
                } else {
                    let extra = 4.2 + hash(i * 13 + 5) * 5.6;
                    if extra > shelf_cap(f.curvature, side) - 1.2 {
                        continue;
                    }
                    (half + extra, natural_drop(extra, false) - 0.06, 5.4 + hash(i * 3 + 2) * 4.8)
                };
                let base = f.pos + f.right * (side * off) + Vec3::Y * y;
                pine(&mut m, base, h, i * 17 + 3 + if side > 0.0 { 101 } else { 0 }, th, snowy && look == Look::Polar);
                if hash(i * 37 + 9) > 0.55 {
                    let b2 = base + f.tangent * 2.2 + f.right * (side * 1.6) + Vec3::Y * (-0.12);
                    pine(&mut m, b2, h * 0.62, i * 41 + 7, th, snowy && look == Look::Polar);
                }
            }
        }
    }

    // ---- deciduous trees, bushes, cacti
    if matches!(look, Look::Hills | Look::Forest | Look::Storm) {
        let density = match look { Look::Hills => 0.92, Look::Forest => 0.62, _ => 0.42 };
        let step_nom = 18.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 4 } else { 8 }) > density {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 17 + 1) - 0.5) * 12.0;
                let f = track.frame(s);
                let shelf = if side < 0.0 { left_shelf } else { right_shelf };
                let extra = if shelf { 4.8 + hash(i * 13 + 7) * 28.0 } else { 4.2 + hash(i * 13 + 7) * 5.4 };
                if extra > shelf_cap(f.curvature, side) - 1.2 {
                    continue;
                }
                let off = half + extra;
                let y = if shelf { shelf_height(look, extra, s, len) - 0.08 } else { natural_drop(extra, false) - 0.05 };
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
        let step_nom = 21.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 3 } else { 7 }) > 0.74 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 17 + 1) - 0.5) * 13.0;
                let f = track.frame(s);
                let extra = 5.0 + hash(i * 13 + 7) * 26.0;
                if extra > shelf_cap(f.curvature, side) - 1.4 {
                    continue;
                }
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
        let step_nom = 24.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 41 + if side < 0.0 { 2 } else { 6 }) > 0.62 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 19 + 1) - 0.5) * 14.0;
                let f = track.frame(s);
                let extra = 10.0 + hash(i * 11 + 7) * 36.0;
                if extra > shelf_cap(f.curvature, side) - 1.6 {
                    continue;
                }
                let off = half + extra;
                let base = f.pos + f.right * (side * off) + Vec3::Y * (shelf_height(look, extra, s, len) - 0.08);
                bush(&mut m, base, 1.8 + hash(i * 7 + 2) * 1.6, i * 23 + 5, th);
            }
        }
    }

    // ---- crystal formations (Crystal fields)
    if look == Look::Crystal {
        let step_nom = 13.0f32;
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for side in [-1.0f32, 1.0] {
            for i in 0..count {
                if hash(i * 31 + if side < 0.0 { 5 } else { 9 }) > 0.82 {
                    continue;
                }
                let s = i as f32 * step + (hash(i * 17 + 1) - 0.5) * 8.0;
                let f = track.frame(s);
                let extra = 4.8 + hash(i * 13 + 7) * 7.5;
                if extra > shelf_cap(f.curvature, side) - 0.9 {
                    continue;
                }
                let off = half + extra;
                let y = natural_drop(extra, false) - 0.15;
                let base = f.pos + f.right * (side * off) + Vec3::Y * y;
                crystal(&mut m, base, 1.8 + hash(i * 5 + 4) * 2.4, i * 19 + 3 + if side > 0.0 { 51 } else { 0 }, th);
            }
        }
    }

    // ---- street lamps
    {
        let step_nom = match look { Look::Hills | Look::Forest => 46.0f32, _ => 38.0 };
        let count = (len / step_nom).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step;
            if track.id == 18 && in_monaco_tunnel(len, s) {
                continue;
            }
            let f = track.frame(s);
            if left_shelf && 2.5 < shelf_cap(f.curvature, -1.0) - 0.3 {
                let d = -(half + 2.5);
                let base = f.pos + f.right * d + Vec3::Y * (shelf_height(look, 2.5, s, len) + 0.02);
                lamp(&mut m, base, f.right, th);
            }
            if i % 2 == 1 {
                let s2 = s + step * 0.5;
                let f2 = track.frame(s2);
                let extra = if right_shelf { 2.5 } else { 1.5 };
                if extra < shelf_cap(f2.curvature, 1.0) - 0.3 {
                    let d2 = half + extra;
                    let y2 = if right_shelf { shelf_height(look, extra, s2, len) + 0.02 } else { natural_drop(extra, look == Look::Coral) - 0.02 };
                    let base2 = f2.pos + f2.right * d2 + Vec3::Y * y2;
                    lamp(&mut m, base2, -f2.right, th);
                }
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
            Look::City | Look::Hills | Look::Forest => &[-1.0, 1.0],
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
                let cap = shelf_cap(f.curvature, side);
                let max_extra = cap - w * 0.5 - 0.8;
                if max_extra < 4.0 {
                    continue;
                }
                let extra = (base_off + hash(i * 17 + 6 + idx) * spread).min(max_extra);
                let d = side * (half + extra);
                let col = palette[((hash(i * 3 + 9 + idx) * 5.99) as usize) % 6];
                let base_y = if small {
                    f.pos.y + shelf_height(look, extra, s, len) - 0.25
                } else {
                    f.pos.y + 0.26
                };
                if !building_prop(&mut m, &f, d, base_y, w, h, col, look, seed) {
                    building(&mut m, &f, d, base_y, w, dep, h, col, seed, th);
                }
                if matches!(look, Look::Coast | Look::City | Look::Harbor) && hash(i * 23 + 5 + idx) > 0.45 {
                    let w2 = if ware { 16.0 + hash(i * 31 + 3 + idx) * 8.0 } else { 8.0 + hash(i * 31 + 3 + idx) * 8.0 };
                    let s2 = s + step * 0.35 + hash(i * 43 + 1 + idx) * step * 0.25;
                    let f2 = track.frame(s2);
                    let cap2 = shelf_cap(f2.curvature, side);
                    let extra2_raw = (base_off + spread + 10.0 + hash(i * 29 + 2 + idx) * 12.0).min(53.0);
                    let extra2 = extra2_raw.min(cap2 - w2 * 0.5 - 0.8);
                    if extra2 < 12.0 {
                        continue;
                    }
                    let d2 = side * (half + extra2);
                    let dep2 = if ware { 8.0 + hash(i * 37 + 4 + idx) * 4.0 } else { 8.0 + hash(i * 37 + 4 + idx) * 6.0 };
                    let h2 = if ware {
                        7.0 + hash(i * 41 + 8 + idx) * 7.0
                    } else if look == Look::Coast {
                        11.0 + hash(i * 41 + 8 + idx).powf(1.4) * 30.0
                    } else {
                        14.0 + hash(i * 41 + 8 + idx).powf(1.4) * 50.0
                    };
                    let col2 = palette[((hash(i * 47 + 2 + idx) * 5.99) as usize) % 6];
                    if !building_prop(&mut m, &f2, d2, f2.pos.y + 0.26, w2, h2, col2, look, seed + 5) {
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
            let cap = shelf_cap(f.curvature, -1.0) - 2.0;
            for row in 0..3u32 {
                let extra = 9.5 + row as f32 * 3.7 + hash(i * 11 + row) * 1.1;
                if extra > cap {
                    continue;
                }
                let d = -(half + extra);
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
            if 21.0 > shelf_cap(f.curvature, -1.0) - 4.0 {
                continue;
            }
            if !crane_prop(&mut m, &f, -(half + 21.0), 0.4) {
                crane(&mut m, &f, -(half + 21.0), 0.4, 24.0 + hash(i * 3 + 1) * 8.0, th);
            }
        }
    }

    // ---- lighthouses on rock outcrops
    if matches!(look, Look::Coast | Look::Harbor | Look::Snow | Look::Polar) {
        for (i, frac) in [0.28f32, 0.68].iter().enumerate() {
            let f = track.frame(track.length * frac);
            let side = if f.curvature > 0.004 { -1.0 } else { 1.0 };
            let d = side * (half + 34.0 + i as f32 * 6.0);
            let p = f.pos + f.right * d;
            if !clear_of_track(p.x, p.z, 26.0) {
                continue;
            }
            let base = Vec3::new(p.x, sea_y, p.z);
            cliff(&mut m, base, 9.0, 15.0, 31 + i as u32 * 7, th, snowy);
            let top = Vec3::new(p.x, sea_y + 15.0 * 0.92, p.z);
            if !lighthouse_prop(&mut m, top, 19.0) {
                lighthouse(&mut m, top, 19.0, th);
            }
        }
    }

    // ---- wind turbines on the hills
    if look == Look::Hills && track.id != 13 {
        for i in 0..7u32 {
            let s = 180.0 + i as f32 * 360.0;
            if s > track.length - 50.0 {
                break;
            }
            let f = track.frame(s);
            let side = if f.curvature.abs() > 0.004 { -f.curvature.signum() } else if i % 2 == 0 { 1.0 } else { -1.0 };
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
                let extra = off - half;
                if look == Look::Hills && extra > shelf_cap(f.curvature, side) - 1.0 {
                    continue;
                }
                let by = if look == Look::Hills {
                    f.pos.y + shelf_height(look, extra, s, len) + 0.05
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
            let r = 32.0 + hash(i * 3 + 1) * 34.0;
            let h = 26.0 + hash(i * 11 + 4) * 46.0;
            let pref = if f.curvature.abs() > 0.003 { -f.curvature.signum() } else { 1.0 };
            for side in [pref, -pref] {
                let q = f.pos + f.right * (side * d);
                let base = Vec3::new(q.x, sea_y, q.z);
                if !clear_of_track(base.x, base.z, r + 26.0) {
                    continue;
                }
                mesa(&mut m, base, r, h, i * 7 + 3, th, false);
                if hash(i * 13 + 2) > 0.5 {
                    let b2 = base + Vec3::new(18.0, 0.0, 12.0);
                    if clear_of_track(b2.x, b2.z, r * 0.6 + 18.0) {
                        mesa(&mut m, b2, r * 0.6, h * 0.7, i * 11 + 5, th, false);
                    }
                }
                break;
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
            let r = 55.0 + hash(i * 3 + 1) * 55.0;
            let h = (36.0 + hash(i * 11 + 4) * 50.0) * if look == Look::Hills { 0.6 } else { 1.0 };
            let pref = if f.curvature.abs() > 0.003 { -f.curvature.signum() } else { 1.0 };
            let mut side = pref;
            let q = f.pos + f.right * (side * d);
            let mut base = Vec3::new(q.x, sea_y, q.z);
            if !clear_of_track(base.x, base.z, r + 28.0) {
                side = -side;
                let q = f.pos + f.right * (side * d);
                base = Vec3::new(q.x, sea_y, q.z);
                if !clear_of_track(base.x, base.z, r + 28.0) {
                    continue;
                }
            }
            if look == Look::Hills {
                // rolling green hills behind the shelf instead of rocky peaks
                let off2 = 118.0 + hash(i * 7 + 2) * 68.0;
                let gr = 48.0 + hash(i * 13 + 5) * 30.0;
                let base2 = f.pos + f.right * (side * off2) + Vec3::Y * (-2.0);
                if clear_of_track(base2.x, base2.z, gr + 22.0) {
                    grass_hill(&mut m, base2, gr, 24.0 + hash(i * 17 + 8) * 26.0, i + 3, th);
                }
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
                let pref = if f.curvature.abs() > 0.003 { -f.curvature.signum() } else { 1.0 };
                let r = if look == Look::Crystal { 12.0 + hash(i * 3 + 2) * 10.0 } else { 26.0 + hash(i * 3 + 1) * 18.0 };
                for side in [pref, -pref] {
                    let q = f.pos + f.right * (side * d);
                    let base = Vec3::new(q.x, sea_y, q.z);
                    if !clear_of_track(base.x, base.z, r + 22.0) {
                        continue;
                    }
                    if look == Look::Crystal {
                        crystal(&mut m, base + Vec3::Y * 4.0, r, i * 9 + 2, th);
                    } else {
                        mesa(&mut m, base, r, 30.0 + hash(i * 11 + 4) * 40.0, i * 5 + 3, th, false);
                    }
                    break;
                }
            }
        }
    }

    // ---- landmarks, grandstand and corner chevrons
    landmarks(&mut m, track, th, look, len);
    decor_props(&mut m, track, th, look, sea_y, &clear_of_track);

    // ---- start / finish arch: a closed lap starts and finishes at the same gate
    {
        let f = track.frame(0.0);
        if !gantry_prop(&mut m, &f) {
            arch(&mut m, &f, th);
        }
    }

    m
}


// ============================================================================
// Extra PBR / glass / emissive set dressing: sailboats, motor yachts, buoys,
// lattice radio towers and hilltop observatories.
// ============================================================================

fn pbr_box(l: &mut Mesh, c: Vec3, h: Vec3, col: [f32; 4], metal: f32, rough: f32) {
    let uv = [metal.clamp(0.0, 1.0), rough.clamp(0.04, 1.0)];
    let (x0, x1, y0, y1, z0, z1) = (c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y, c.z - h.z, c.z + h.z);
    let mut q = |a: Vec3, b: Vec3, cc: Vec3, d: Vec3, n: Vec3| {
        l.quad_uv(a, b, cc, d, n, col, PROP_KIND, [uv; 4]);
    };
    q(Vec3::new(x0, y0, z1), Vec3::new(x1, y0, z1), Vec3::new(x1, y1, z1), Vec3::new(x0, y1, z1), Vec3::Z);
    q(Vec3::new(x1, y0, z0), Vec3::new(x0, y0, z0), Vec3::new(x0, y1, z0), Vec3::new(x1, y1, z0), Vec3::NEG_Z);
    q(Vec3::new(x1, y0, z1), Vec3::new(x1, y0, z0), Vec3::new(x1, y1, z0), Vec3::new(x1, y1, z1), Vec3::X);
    q(Vec3::new(x0, y0, z0), Vec3::new(x0, y0, z1), Vec3::new(x0, y1, z1), Vec3::new(x0, y1, z0), Vec3::NEG_X);
    q(Vec3::new(x0, y1, z0), Vec3::new(x1, y1, z0), Vec3::new(x1, y1, z1), Vec3::new(x0, y1, z1), Vec3::Y);
    q(Vec3::new(x0, y0, z1), Vec3::new(x1, y0, z1), Vec3::new(x1, y0, z0), Vec3::new(x0, y0, z0), Vec3::NEG_Y);
}

fn sailboat(m: &mut Mesh, base: Vec3, yaw: f32, scale: f32, hull: [f32; 4], sail: [f32; 4], seed: u32) {
    let mut l = Mesh::new();
    let white = [0.92, 0.94, 0.96, 1.0];
    let deck = [0.72, 0.52, 0.32, 1.0];
    let glass = [0.07, 0.12, 0.18, 1.0];
    pbr_box(&mut l, Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.78, 0.46, 2.0), hull, 0.18, 0.16);
    // bow wedge
    let zf = 2.0;
    let bow = 2.5;
    l.tri(Vec3::new(-0.78, 0.68, zf), Vec3::new(0.78, 0.68, zf), Vec3::new(0.0, 0.68, bow), Vec3::Y, hull, PROP_KIND, false);
    l.tri(Vec3::new(-0.78, -0.24, zf), Vec3::new(0.78, -0.24, zf), Vec3::new(0.0, -0.10, bow), Vec3::NEG_Y, hull, PROP_KIND, false);
    l.tri(Vec3::new(-0.78, -0.24, zf), Vec3::new(0.0, -0.10, bow), Vec3::new(-0.78, 0.68, zf), Vec3::NEG_X, hull, PROP_KIND, false);
    l.tri(Vec3::new(0.78, -0.24, zf), Vec3::new(0.78, 0.68, zf), Vec3::new(0.0, -0.10, bow), Vec3::X, hull, PROP_KIND, false);
    pbr_box(&mut l, Vec3::new(0.0, 0.70, -0.15), Vec3::new(0.84, 0.05, 2.05), deck, 0.1, 0.55);
    // cabin + glass strip
    pbr_box(&mut l, Vec3::new(0.0, 0.98, -0.55), Vec3::new(0.5, 0.26, 0.85), white, 0.15, 0.22);
    for sx in [-1.0f32, 1.0] {
        l.quad_uv(
            Vec3::new(sx * 0.505, 1.0, -1.15),
            Vec3::new(sx * 0.505, 1.0, 0.05),
            Vec3::new(sx * 0.505, 1.17, 0.05),
            Vec3::new(sx * 0.505, 1.17, -1.15),
            Vec3::new(sx, 0.0, 0.0), glass, GLASS_KIND, [[0.0, 0.0]; 4],
        );
    }
    // mast, boom, sails
    let mast_c = [0.82, 0.84, 0.88, 1.0];
    pbr_box(&mut l, Vec3::new(0.0, 4.2, 0.15), Vec3::new(0.06, 3.5, 0.06), mast_c, 0.85, 0.28);
    pbr_box(&mut l, Vec3::new(0.0, 1.62, -0.92), Vec3::new(0.045, 0.045, 1.1), mast_c, 0.85, 0.28);
    let s1 = sail;
    let s2 = [sail[0] * 0.86, sail[1] * 0.88, sail[2] * 0.92, 1.0];
    l.tri(Vec3::new(0.0, 7.55, 0.13), Vec3::new(0.0, 1.70, 0.13), Vec3::new(0.0, 1.70, -1.95), Vec3::NEG_X, s1, 0.0, false);
    l.tri(Vec3::new(0.0, 7.3, 0.2), Vec3::new(0.0, 1.2, 0.95), Vec3::new(0.0, 1.2, 0.25), Vec3::NEG_X, s2, 0.0, false);
    // nav lights
    pbr_box(&mut l, Vec3::new(0.0, 7.72, 0.15), Vec3::new(0.07, 0.07, 0.07), [1.0, 0.86, 0.55, 1.0], 0.0, 0.3);
    let _ = seed;
    let mat = Mat4::from_translation(base) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(scale));
    m.append(&l, &mat, None);
}

fn motor_yacht(m: &mut Mesh, base: Vec3, yaw: f32, scale: f32, hull: [f32; 4], accent: [f32; 4], seed: u32) {
    let mut l = Mesh::new();
    let white = [0.93, 0.94, 0.96, 1.0];
    let deck = [0.28, 0.19, 0.11, 1.0];
    let glass = [0.05, 0.10, 0.16, 1.0];
    let steel = [0.7, 0.73, 0.78, 1.0];
    // hull + bow
    pbr_box(&mut l, Vec3::new(0.0, 0.35, -0.4), Vec3::new(1.25, 0.72, 3.2), hull, 0.35, 0.12);
    let zf = 2.8;
    let bow = 4.2;
    l.tri(Vec3::new(-1.25, 1.07, zf), Vec3::new(1.25, 1.07, zf), Vec3::new(0.0, 1.07, bow), Vec3::Y, hull, PROP_KIND, false);
    l.tri(Vec3::new(-1.25, -0.37, zf), Vec3::new(1.25, -0.37, zf), Vec3::new(0.0, -0.12, bow), Vec3::NEG_Y, hull, PROP_KIND, false);
    l.tri(Vec3::new(-1.25, -0.37, zf), Vec3::new(0.0, -0.12, bow), Vec3::new(-1.25, 1.07, zf), Vec3::NEG_X, hull, PROP_KIND, false);
    l.tri(Vec3::new(1.25, -0.37, zf), Vec3::new(1.25, 1.07, zf), Vec3::new(0.0, -0.12, bow), Vec3::X, hull, PROP_KIND, false);
    // accent rubbing strake
    pbr_box(&mut l, Vec3::new(0.0, 0.86, -0.4), Vec3::new(1.29, 0.06, 3.24), accent, 0.5, 0.2);
    pbr_box(&mut l, Vec3::new(0.0, 1.10, -0.55), Vec3::new(1.28, 0.05, 3.05), deck, 0.1, 0.5);
    // main saloon
    pbr_box(&mut l, Vec3::new(0.0, 1.62, -0.9), Vec3::new(1.0, 0.5, 1.8), white, 0.2, 0.14);
    for sx in [-1.0f32, 1.0] {
        l.quad_uv(
            Vec3::new(sx * 1.005, 1.42, -2.5),
            Vec3::new(sx * 1.005, 1.42, 0.72),
            Vec3::new(sx * 1.005, 1.78, 0.72),
            Vec3::new(sx * 1.005, 1.78, -2.5),
            Vec3::new(sx, 0.0, 0.0), glass, GLASS_KIND, [[0.0, 0.0]; 4],
        );
    }
    // flybridge
    pbr_box(&mut l, Vec3::new(0.0, 2.45, -1.35), Vec3::new(0.72, 0.38, 1.25), white, 0.2, 0.14);
    for sx in [-1.0f32, 1.0] {
        l.quad_uv(
            Vec3::new(sx * 0.725, 2.28, -2.42),
            Vec3::new(sx * 0.725, 2.28, -0.25),
            Vec3::new(sx * 0.725, 2.58, -0.25),
            Vec3::new(sx * 0.725, 2.58, -2.42),
            Vec3::new(sx, 0.0, 0.0), glass, GLASS_KIND, [[0.0, 0.0]; 4],
        );
    }
    // radar arch, mast, antennas
    pbr_box(&mut l, Vec3::new(0.0, 3.25, -2.1), Vec3::new(0.55, 0.12, 0.10), white, 0.3, 0.2);
    for sx in [-1.0f32, 1.0] {
        pbr_box(&mut l, Vec3::new(sx * 0.52, 2.96, -2.1), Vec3::new(0.08, 0.34, 0.12), white, 0.3, 0.2);
        pbr_box(&mut l, Vec3::new(sx * 0.38, 4.0, -2.1), Vec3::new(0.025, 0.65, 0.025), steel, 0.8, 0.3);
    }
    pbr_box(&mut l, Vec3::new(0.0, 3.72, -2.1), Vec3::new(0.28, 0.16, 0.28), white, 0.3, 0.18);
    pbr_box(&mut l, Vec3::new(0.0, 3.95, -2.1), Vec3::new(0.07, 0.07, 0.07), [1.0, 0.88, 0.62, 1.0], 0.0, 0.3);
    let _ = seed;
    let mat = Mat4::from_translation(base) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(scale));
    m.append(&l, &mat, None);
}

fn buoy(m: &mut Mesh, base: Vec3, scale: f32, col: [f32; 4]) {
    let mut l = Mesh::new();
    let white = [0.9, 0.92, 0.94, 1.0];
    let dark = [0.12, 0.13, 0.16, 1.0];
    pbr_box(&mut l, Vec3::new(0.0, 0.18, 0.0), Vec3::new(0.62, 0.28, 0.62), col, 0.2, 0.35);
    tube(&mut l, Vec3::new(0.0, 0.46, 0.0), Vec3::new(0.0, 1.45, 0.0), 0.44, 0.30, white, white, 8, 0.0, 0.0);
    pbr_box(&mut l, Vec3::new(0.0, 1.15, 0.0), Vec3::new(0.47, 0.10, 0.47), col, 0.3, 0.3);
    pbr_box(&mut l, Vec3::new(0.0, 1.72, 0.0), Vec3::new(0.10, 0.22, 0.10), dark, 0.7, 0.35);
    pbr_box(&mut l, Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.13, 0.13, 0.13), col.map(|v| v * 1.6).map(|v| v.min(1.0)), 0.0, 0.3);
    let mat = Mat4::from_translation(base) * Mat4::from_scale(Vec3::splat(scale));
    m.append(&l, &mat, None);
}

fn radio_tower(m: &mut Mesh, base: Vec3, h: f32, th: &Theme) {
    let mut l = Mesh::new();
    let steel = [0.58, 0.60, 0.64, 1.0];
    let red = [0.85, 0.16, 0.12, 1.0];
    let beacon = [1.0, 0.22, 0.16, 1.0];
    let segs = 9u32;
    for k in 0..segs {
        let t0 = k as f32 / segs as f32;
        let t1 = (k + 1) as f32 / segs as f32;
        let w0 = 1.9 - 1.45 * t0;
        let w1 = 1.9 - 1.45 * t1;
        let y0 = h * t0;
        let y1 = h * t1;
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let mid = Vec3::new(sx * (w0 + w1) * 0.5, (y0 + y1) * 0.5, sz * (w0 + w1) * 0.5);
            pbr_box(&mut l, mid, Vec3::new(0.09, (y1 - y0) * 0.5, 0.09), steel, 0.82, 0.34);
        }
        for s in [-1.0f32, 1.0] {
            // horizontal ring + X-brace approximations
            pbr_box(&mut l, Vec3::new(0.0, y1, s * w1), Vec3::new(w1, 0.045, 0.045), steel, 0.82, 0.34);
            pbr_box(&mut l, Vec3::new(s * w1, y1, 0.0), Vec3::new(0.045, 0.045, w1), steel, 0.82, 0.34);
            let diag = ((y1 - y0).powi(2) + (w0 + w1).powi(2)).sqrt() * 0.5;
            let ang = ((w0 + w1) / (y1 - y0)).atan();
            let rot = Mat4::from_translation(Vec3::new(0.0, (y0 + y1) * 0.5, s * (w0 + w1) * 0.5)) * Mat4::from_rotation_z(ang * s);
            let mut d = Mesh::new();
            pbr_box(&mut d, Vec3::ZERO, Vec3::new(0.035, diag, 0.035), steel, 0.82, 0.34);
            l.append(&d, &rot, None);
        }
        if k % 3 == 1 {
            pbr_box(&mut l, Vec3::new(w0, y0 + 0.5, 0.0), Vec3::new(0.15, 0.15, 0.15), beacon, 0.0, 0.4);
        }
        let _ = red;
    }
    pbr_box(&mut l, Vec3::new(0.0, h + 2.2, 0.0), Vec3::new(0.10, 2.2, 0.10), steel, 0.85, 0.28);
    pbr_box(&mut l, Vec3::new(0.0, h + 4.5, 0.0), Vec3::new(0.26, 0.26, 0.26), beacon, 0.0, 0.3);
    let _ = th;
    let mat = Mat4::from_translation(base);
    m.append(&l, &mat, None);
}

fn observatory(m: &mut Mesh, base: Vec3, scale: f32, th: &Theme) {
    let mut l = Mesh::new();
    let white = c3([0.88, 0.90, 0.93], 1.0);
    let trim = c3(mix3(th.building[1], [0.75, 0.78, 0.84], 0.4), 1.0);
    let dark = [0.05, 0.06, 0.09, 1.0];
    let glow = [1.0, 0.78, 0.42, 1.0];
    tube(&mut l, Vec3::ZERO, Vec3::Y * 4.2, 5.4, 4.7, white, white, 18, 0.0, 0.02);
    pbr_box(&mut l, Vec3::new(0.0, 4.35, 0.0), Vec3::new(5.0, 0.22, 5.0), trim, 0.45, 0.4);
    // dome rings
    let rings = 6u32;
    for k in 0..rings {
        let t0 = k as f32 / rings as f32;
        let t1 = (k + 1) as f32 / rings as f32;
        let r0 = 4.5 * (1.0 - t0 * t0).sqrt();
        let r1 = 4.5 * (1.0 - t1 * t1).sqrt();
        let y0 = 4.5 + 4.0 * t0;
        let y1 = 4.5 + 4.0 * t1;
        tube(&mut l, Vec3::new(0.0, y0, 0.0), Vec3::new(0.0, y1, 0.0), r0.max(0.2), r1.max(0.15), white, white, 18, 0.0, 0.03);
    }
    // observation slit
    pbr_box(&mut l, Vec3::new(0.0, 8.35, 0.0), Vec3::new(0.62, 0.16, 4.6), dark, 0.5, 0.25);
    pbr_box(&mut l, Vec3::new(0.0, 8.55, 0.0), Vec3::new(0.34, 0.12, 4.4), [0.10, 0.14, 0.22, 1.0], 0.6, 0.2);
    // entrance + windows
    pbr_box(&mut l, Vec3::new(0.0, 1.25, 5.36), Vec3::new(0.85, 1.25, 0.12), dark, 0.3, 0.25);
    for k in 0..4 {
        let a = (k as f32 + 0.5) * TAU_2 / 4.0 + 0.4;
        let p = Vec3::new(a.cos() * 5.2, 2.6, a.sin() * 5.2);
        pbr_box(&mut l, p, Vec3::new(0.42, 0.42, 0.2), glow, 0.0, 0.4);
    }
    let _ = th;
    let mat = Mat4::from_translation(base) * Mat4::from_scale(Vec3::splat(scale));
    m.append(&l, &mat, None);
}

fn decor_props(
    m: &mut Mesh,
    track: &Track,
    th: &Theme,
    look: Look,
    sea_y: f32,
    clear_of_track: &dyn Fn(f32, f32, f32) -> bool,
) {
    let len = track.length;
    let half = track.half_width;
    let (ls, rs) = shelf_sides(look);
    let water_sides: Vec<f32> = match look {
        Look::Coast => vec![1.0],
        Look::Harbor => vec![1.0],
        Look::Snow | Look::Polar | Look::Coral | Look::Storm => vec![-1.0, 1.0],
        _ => vec![],
    };
    let _ = (ls, rs);
    let hull_cols = [
        [0.92, 0.94, 0.96, 1.0],
        [0.06, 0.16, 0.30, 1.0],
        [0.62, 0.10, 0.14, 1.0],
        [0.86, 0.88, 0.90, 1.0],
        [0.08, 0.30, 0.28, 1.0],
    ];
    let sail_cols = [
        [0.94, 0.94, 0.92, 1.0],
        [0.98, 0.84, 0.52, 1.0],
        [0.90, 0.36, 0.30, 1.0],
        [0.86, 0.92, 1.0, 0.98],
    ];
    // ---- buoys marking the water edge
    for &side in &water_sides {
        let count = (len / 145.0).round().max(1.0) as u32;
        let step = len / count as f32;
        for i in 0..count {
            let s = i as f32 * step + hash(i * 3 + 11 + side as u32 * 7) * step * 0.5;
            let f = track.frame(s);
            let extra = 29.0 + hash(i * 7 + 5) * 15.0;
            let q = f.pos + f.right * (side * (half + extra));
            if !clear_of_track(q.x, q.z, 12.0) {
                continue;
            }
            let col = if i % 3 == 0 { [0.05, 0.55, 0.36, 1.0] } else { [0.86, 0.12, 0.10, 1.0] };
            buoy(m, Vec3::new(q.x, sea_y, q.z), 0.85 + hash(i * 5 + 2) * 0.35, col);
        }
    }
    // ---- sailboats and motor yachts further offshore
    let big_water = matches!(look, Look::Coast | Look::Harbor | Look::Coral | Look::Storm);
    if big_water {
        for &side in &water_sides {
            let count = (len / 190.0).round().max(1.0) as u32;
            let step = len / count as f32;
            for i in 0..count {
                let s = i as f32 * step + hash(i * 13 + 7 + side as u32 * 5) * step * 0.6;
                let f = track.frame(s);
                let extra = 52.0 + hash(i * 11 + 3) * 78.0;
                let q = f.pos + f.right * (side * (half + extra));
                if !clear_of_track(q.x, q.z, 24.0) {
                    continue;
                }
                let base = Vec3::new(q.x, sea_y, q.z);
                let yaw = hash(i * 19 + 4) * TAU_2;
                let hull = hull_cols[(i as usize * 3 + side as usize) % hull_cols.len()];
                if i % 3 == 1 {
                    motor_yacht(m, base, yaw, 1.15 + hash(i * 5 + 1) * 0.5, hull, c3(th.accent, 1.0), i * 17 + 3);
                } else {
                    let sail = sail_cols[(i as usize + side as usize) % sail_cols.len()];
                    sailboat(m, base, yaw, 0.95 + hash(i * 7 + 2) * 0.45, hull, sail, i * 23 + 5);
                }
            }
        }
    } else if matches!(look, Look::Snow | Look::Polar) {
        // a lone fishing trawler near the ice
        for i in 0..3u32 {
            let s = len * (0.24 + i as f32 * 0.27);
            let f = track.frame(s);
            let q = f.pos + f.right * (half + 60.0 + i as f32 * 12.0);
            if clear_of_track(q.x, q.z, 22.0) {
                motor_yacht(m, Vec3::new(q.x, sea_y, q.z), 0.6 + i as f32 * 1.4, 1.05, [0.18, 0.24, 0.30, 1.0], c3(th.accent, 1.0), i * 31 + 9);
            }
        }
    }

    // ---- lattice radio towers on high ground
    let tower_looks = matches!(look, Look::Hills | Look::Forest | Look::Snow | Look::Polar | Look::Desert | Look::Coast | Look::Storm);
    if tower_looks {
        let has_shelf = ls || rs;
        for i in 0..4u32 {
            let s = len * (0.14 + i as f32 * 0.24) + hash(i * 7 + 2) * 60.0;
            let f = track.frame(s % len);
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let extra = if has_shelf { 36.0 + hash(i * 5 + 1) * 26.0 } else { 34.0 + hash(i * 5 + 1) * 10.0 };
            if has_shelf {
                if !(if side < 0.0 { ls } else { rs }) || extra > shelf_cap(f.curvature, side) - 4.0 {
                    continue;
                }
            }
            let q = f.pos + f.right * (side * (half + extra));
            if !clear_of_track(q.x, q.z, 18.0) {
                continue;
            }
            let gy = if has_shelf {
                f.pos.y + shelf_height(look, extra, s % len, len) - 0.2
            } else {
                sea_y - 0.5
            };
            let h = 34.0 + hash(i * 11 + 6) * 26.0 + if look == Look::Desert { 12.0 } else { 0.0 };
            radio_tower(m, Vec3::new(q.x, gy, q.z), h, th);
        }
    }

    // ---- hilltop observatories
    if matches!(look, Look::Hills | Look::Forest | Look::Snow) && (ls || rs) {
        for i in 0..2u32 {
            let s = len * (0.33 + i as f32 * 0.36);
            let f = track.frame(s);
            let side = if i == 0 { 1.0 } else { -1.0 };
            if !(if side < 0.0 { ls } else { rs }) {
                continue;
            }
            let extra = 58.0 + hash(i * 9 + 3) * 22.0;
            if extra > shelf_cap(f.curvature, side) - 8.0 {
                continue;
            }
            let q = f.pos + f.right * (side * (half + extra));
            if !clear_of_track(q.x, q.z, 34.0) {
                continue;
            }
            let gy = f.pos.y + shelf_height(look, extra, s, len) - 0.3;
            observatory(m, Vec3::new(q.x, gy, q.z), 0.85 + hash(i * 7 + 1) * 0.3, th);
        }
    }
}

/// Circular showroom turntable: glossy dark platform with a neon rim.
/// Neutral studio hall for the garage showroom: satin floor, cyclorama wall and
/// overhead softboxes, centred at `base` (road-surface height). Independent of
/// the track's time of day so dark cars stay readable.
pub fn build_studio(base: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let seg = 36usize;
    let fy = base.y;
    let r_in = 10.0f32;
    let r_out = 30.0f32;
    let wall_h = 14.0f32;
    let floor_c = [0.060, 0.062, 0.072, 1.0];
    let floor_c2 = [0.038, 0.040, 0.048, 1.0];
    let wall_lo = [0.030, 0.032, 0.040, 1.0];
    let wall_hi = [0.075, 0.080, 0.100, 1.0];
    let soft = [0.42, 0.44, 0.48, 1.0];
    let soft_side = [0.24, 0.25, 0.29, 1.0];
    let ring = |i: usize, rr: f32, y: f32| -> Vec3 {
        let a = i as f32 / seg as f32 * TAU_2;
        Vec3::new(base.x + a.cos() * rr, y, base.z + a.sin() * rr)
    };
    let o = Vec3::new(base.x, fy, base.z);
    for i in 0..seg {
        let (a, b) = (i, (i + 1) % seg);
        // floor: inner satin disc + darker outer apron
        m.quad_uv(o, o, ring(a, r_in, fy), ring(b, r_in, fy), Vec3::Y, floor_c, PROP_KIND, [[0.0, 0.42]; 4]);
        m.quad_uv(ring(a, r_in, fy), ring(b, r_in, fy), ring(b, r_out, fy), ring(a, r_out, fy), Vec3::Y, floor_c2, PROP_KIND, [[0.0, 0.58]; 4]);
        // cyclorama wall (inward facing), darker near the floor, lighter above
        let n = Vec3::new(-(ring(a, 1.0, 0.0).x - base.x), 0.0, -(ring(a, 1.0, 0.0).z - base.z));
        let mid_y = fy + wall_h * 0.45;
        m.quad_uv(ring(a, r_out, fy), ring(b, r_out, fy), ring(b, r_out, mid_y), ring(a, r_out, mid_y), n, wall_lo, PROP_KIND, [[0.0, 0.78]; 4]);
        m.quad_uv(ring(a, r_out, mid_y), ring(b, r_out, mid_y), ring(b, r_out, fy + wall_h), ring(a, r_out, fy + wall_h), n, wall_hi, PROP_KIND, [[0.0, 0.72]; 4]);
    }
    // overhead softbox above the podium
    let top = fy + wall_h * 0.82;
    let sb = |sx: f32, sz: f32| Vec3::new(base.x + sx, top, base.z + sz);
    m.quad(sb(-5.5, 2.6), sb(5.5, 2.6), sb(5.5, -2.6), sb(-5.5, -2.6), Vec3::NEG_Y, soft, EMIT_KIND, false);
    // two side soft panels facing the centre
    for s in [-1.0f32, 1.0] {
        let x0 = base.x + s * 18.0;
        let x1 = base.x + s * 11.0;
        let y0 = fy + 2.2;
        let y1 = fy + 9.5;
        let z = 9.0f32;
        let p = |x: f32, y: f32, zz: f32| Vec3::new(x, y, base.z + zz);
        let n = Vec3::new(-s, 0.0, 0.0);
        m.quad(p(x0, y0, -z), p(x0, y0, z), p(x1, y1, z), p(x1, y1, -z), n, soft_side, EMIT_KIND, false);
    }
    m
}

pub fn showroom_podium() -> Mesh {
    let mut m = Mesh::new();
    let seg = 48usize;
    let r_in = 2.55f32;
    let r_out = 3.20f32;
    let r_rim = 3.34f32;
    let y = 0.01f32;
    let dark = [0.035, 0.038, 0.055, 1.0];
    let band = [0.085, 0.09, 0.115, 1.0];
    let glow = [1.0, 0.24, 0.62, 1.0];
    for i in 0..seg {
        let a0 = i as f32 / seg as f32 * TAU_2;
        let a1 = (i + 1) as f32 / seg as f32 * TAU_2;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let d = |a: f32, b: f32, rr: f32| Vec3::new(a * rr, y, b * rr);
        // inner glossy disc (fan as degenerate quad pairs)
        let o = Vec3::new(0.0, y, 0.0);
        m.quad_uv(o, o, d(c0, s0, r_in), d(c1, s1, r_in), Vec3::Y, dark, PROP_KIND, [[0.92, 0.16]; 4]);
        // brushed outer band
        m.quad_uv(
            d(c0, s0, r_in), d(c1, s1, r_in), d(c1, s1, r_out), d(c0, s0, r_out),
            Vec3::Y, band, PROP_KIND, [[0.78, 0.38]; 4],
        );
        // neon rim strip
        m.quad_uv(
            d(c0, s0, r_out), d(c1, s1, r_out), d(c1, s1, r_rim), d(c0, s0, r_rim),
            Vec3::Y, glow, EMIT_KIND, [[0.0, 0.0]; 4],
        );
        // side skirt down to the road
        let top0 = d(c0, s0, r_rim);
        let top1 = d(c1, s1, r_rim);
        let bot0 = Vec3::new(top0.x, -0.22, top0.z);
        let bot1 = Vec3::new(top1.x, -0.22, top1.z);
        let n = Vec3::new(c0 + c1, 0.0, s0 + s1).normalize_or_zero();
        m.quad_uv(bot0, bot1, top1, top0, n, band, PROP_KIND, [[0.65, 0.4]; 4]);
    }
    m
}

#[cfg(test)]
mod landmark_tests {
    use super::*;
    use std::collections::HashSet;

    fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    #[test]
    fn map_landmarks_are_unique() {
        let mut hashes = HashSet::new();
        for id in 0..28 {
            let t = Track::map(id);
            let mut m = Mesh::new();
            map_landmarks(&mut m, &t, &t.theme);
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = Vec3::splat(f32::MIN);
            for v in &m.verts {
                let p = Vec3::from_array(v.pos);
                lo = lo.min(p);
                hi = hi.max(p);
            }
            let c = (lo + hi) * 0.5;
            let mut h = fnv(0xcbf29ce484222325, &(m.verts.len() as u64).to_le_bytes());
            h = fnv(h, &(m.idx.len() as u64).to_le_bytes());
            for v in &m.verts {
                let p = (Vec3::from_array(v.pos) - c) * 8.0;
                for x in [p.x.round() as i32, p.y.round() as i32, p.z.round() as i32] {
                    h = fnv(h, &x.to_le_bytes());
                }
                h = fnv(h, &v.kind.to_bits().to_le_bytes());
                for ch in v.color {
                    h = fnv(h, &((ch * 16.0).round() as i32).to_le_bytes());
                }
            }
            for &i in &m.idx {
                h = fnv(h, &i.to_le_bytes());
            }
            println!(
                "map {:2} {:22} verts={:5} tris={:5} hash={:016x}",
                id,
                t.name,
                m.verts.len(),
                m.idx.len() / 3,
                h
            );
            assert!(m.verts.len() >= 250, "map {id} landmarks too small: {}", m.verts.len());
            assert!(m.idx.len() >= 300, "map {id} landmarks too few triangles");
            assert!(hashes.insert(h), "map {id} has duplicate landmark geometry");
        }
        assert_eq!(hashes.len(), 28);
    }

    #[test]
    fn map_landmarks_clear_road() {
        for id in (0..=10).chain(23..=27) {
            let t = Track::map(id);
            let mut m = Mesh::new();
            map_landmarks(&mut m, &t, &t.theme);
            let mut worst = f32::MAX;
            let mut worst_v = [0.0f32; 3];
            for v in &m.verts {
                let p = Vec3::from_array(v.pos);
                let mut best = f32::MAX;
                let mut by = 0.0;
                for i in 0..160 {
                    let c = t.center(i as f32 / 160.0 * t.length);
                    let d2 = (c.x - p.x) * (c.x - p.x) + (c.z - p.z) * (c.z - p.z);
                    if d2 < best {
                        best = d2;
                        by = c.y;
                    }
                }
                if (p.y - by).abs() < 4.5 {
                    let clr = best.sqrt() - t.half_width;
                    if clr < worst {
                        worst = clr;
                        worst_v = p.to_array();
                    }
                }
            }
            println!("map {id:2} min clearance {:.2}m at {:?}", worst, worst_v);
            assert!(worst > 0.0, "map {id} landmark intrudes on road: {:.2}m at {:?}", worst, worst_v);
        }
    }
}
