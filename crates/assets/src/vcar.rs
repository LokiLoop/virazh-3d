//! Parser for the compact `.vcar` car model format produced by `scripts/build_cars.py`.

use crate::Vertex;
use glam::Vec3;

pub const PART_COUNT: usize = 6;

#[derive(Debug)]
pub struct CarPart {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub pivot: Vec3,
}

#[derive(Debug)]
pub struct CarData {
    pub parts: Vec<CarPart>,
}

impl CarData {
    /// Height the lowest tyre/body vertex sits below the model origin (>= 0).
    /// Wheels are stored relative to their own pivot, body/glass relative to the car centre;
    /// shifting by this lift puts every wheel flush on the road surface.
    pub fn ground_lift(&self) -> f32 {
        let mut min_y = f32::INFINITY;
        for (i, part) in self.parts.iter().enumerate() {
            let offset = if i >= 2 { part.pivot.y } else { 0.0 };
            for v in &part.verts {
                min_y = min_y.min(offset + v.pos[1]);
            }
        }
        if min_y.is_finite() { (-min_y).max(0.0) } else { 0.0 }
    }

    /// Wheel visual radius (half of the local Y span) with a pivot-height fallback.
    pub fn wheel_radius(&self, wheel: usize) -> f32 {
        let Some(part) = self.parts.get(2 + wheel) else { return 0.33 };
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in &part.verts {
            lo = lo.min(v.pos[1]);
            hi = hi.max(v.pos[1]);
        }
        let r = (hi - lo) * 0.5;
        if r.is_finite() && r > 0.05 { r } else { part.pivot.y.max(0.16) }
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.data.len() {
            return Err("vcar truncated".into());
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i8(&mut self) -> Result<i8, String> {
        Ok(self.take(1)?[0] as i8)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
}

pub fn parse_vcar(data: &[u8]) -> Result<CarData, String> {
    let mut c = Cursor { data, pos: 0 };
    if c.take(4)? != b"VCAR" {
        return Err("bad vcar magic".into());
    }
    let version = c.u32()?;
    if version != 1 && version != 2 {
        return Err(format!("unsupported vcar version {version}"));
    }
    let nparts = c.u32()? as usize;
    if nparts != PART_COUNT {
        return Err(format!("unexpected vcar part count {nparts}"));
    }
    struct Head {
        center: Vec3,
        half: Vec3,
        pivot: Vec3,
        nv: usize,
        ni: usize,
    }
    let mut heads = Vec::with_capacity(PART_COUNT);
    for _ in 0..PART_COUNT {
        let mut f = || -> Result<f32, String> {
            let b = c.take(4)?;
            Ok(f32::from_le_bytes(b.try_into().unwrap()))
        };
        let center = Vec3::new(f()?, f()?, f()?);
        let half = Vec3::new(f()?, f()?, f()?);
        let pivot = Vec3::new(f()?, f()?, f()?);
        let nv = c.u32()? as usize;
        let ni = c.u32()? as usize;
        if nv > 200_000 || ni > 1_000_000 {
            return Err("vcar part too large".into());
        }
        heads.push(Head { center, half, pivot, nv, ni });
    }
    let mut parts = Vec::with_capacity(PART_COUNT);
    for h in heads {
        let mut verts = Vec::with_capacity(h.nv);
        for _ in 0..h.nv {
            let qx = c.i16()? as f32 / 32767.0;
            let qy = c.i16()? as f32 / 32767.0;
            let qz = c.i16()? as f32 / 32767.0;
            let (metal, rough) = if version >= 2 {
                (c.u8()?, c.u8()?)
            } else {
                let _pad = c.u16()?;
                (255u8, 255u8)
            };
            let nx = c.i8()? as f32 / 127.0;
            let ny = c.i8()? as f32 / 127.0;
            let nz = c.i8()? as f32 / 127.0;
            let flags = c.u8()?;
            let u = c.u16()? as f32 / 65535.0;
            let v = c.u16()? as f32 / 65535.0;
            let r = c.u8()? as f32 / 255.0;
            let g = c.u8()? as f32 / 255.0;
            let b = c.u8()? as f32 / 255.0;
            let a = c.u8()? as f32 / 255.0;
            let pos = h.center + Vec3::new(qx, qy, qz) * h.half;
            let normal = Vec3::new(nx, ny, nz).normalize_or_zero().to_array();
            let kind = if version >= 2 {
                // material word read by vs_model through bitcast<u32>(kind); never NaN (exponent < 30)
                let em_byte = if flags & 8 != 0 { 217u32 } else { 0u32 };
                let bits = (flags & 15) as u32 | (metal as u32) << 4 | (rough as u32) << 12 | em_byte << 20;
                f32::from_bits(bits)
            } else {
                let em = if flags & 2 != 0 { 0.85 } else { 0.0 };
                if flags & 1 != 0 { 10.0 + em } else { em }
            };
            verts.push(Vertex {
                pos: pos.to_array(),
                normal,
                color: [r, g, b, a],
                uv: [u, v],
                kind,
            });
        }
        let mut indices = Vec::with_capacity(h.ni);
        for _ in 0..h.ni {
            indices.push(c.u16()? as u32);
        }
        parts.push(CarPart { verts, indices, pivot: h.pivot });
    }
    Ok(CarData { parts })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct W(Vec<u8>);
    impl W {
        fn u32(&mut self, v: u32) { self.0.extend_from_slice(&v.to_le_bytes()); }
        fn i16(&mut self, v: i16) { self.0.extend_from_slice(&v.to_le_bytes()); }
        fn u16(&mut self, v: u16) { self.0.extend_from_slice(&v.to_le_bytes()); }
        fn u8(&mut self, v: u8) { self.0.push(v); }
        fn i8(&mut self, v: i8) { self.0.push(v as u8); }
        fn f32(&mut self, v: f32) { self.0.extend_from_slice(&v.to_le_bytes()); }
    }

    fn model(version: u32) -> Vec<u8> {
        let mut w = W(b"VCAR".to_vec());
        w.u32(version);
        w.u32(PART_COUNT as u32);
        for p in 0..PART_COUNT {
            for v in [-1.0f32, 2.5, 0.5] { w.f32(v); }
            for v in [1.0f32, 1.0, 2.0] { w.f32(v); }
            for _ in 0..3 { w.f32(p as f32); }
            w.u32(3);
            w.u32(3);
        }
        for _ in 0..PART_COUNT {
            for (i, q) in [(0i16, 0i16, 0i16), (16384, 0, 0), (0, 32767, -32768)].iter().enumerate() {
                w.i16(q.0); w.i16(q.1); w.i16(q.2);
                if version >= 2 { w.u8(100); w.u8(200); } else { w.u16(0); }
                w.i8(0); w.i8(0); w.i8(127);
                w.u8(if i == 0 { if version >= 2 { 8 } else { 2 } } else { 0 });
                w.u16(0); w.u16(65535);
                w.u8(255); w.u8(128); w.u8(0); w.u8(255);
            }
            for i in [0u16, 1, 2] { w.u16(i); }
        }
        w.0
    }

    #[test]
    fn parses_v2() {
        let d = parse_vcar(&model(2)).unwrap();
        assert_eq!(d.parts.len(), PART_COUNT);
        let p = &d.parts[2];
        assert_eq!(p.verts.len(), 3);
        assert_eq!(p.indices, vec![0, 1, 2]);
        assert_eq!(p.pivot, Vec3::splat(2.0));
        let v = &p.verts[0];
        assert!((v.pos[0] + 1.0).abs() < 1e-5 && (v.pos[1] - 2.5).abs() < 1e-5);
        assert!((v.color[0] - 1.0).abs() < 1e-6 && (v.color[3] - 1.0).abs() < 1e-6);
        assert_eq!(v.uv, [0.0, 1.0]);
        assert_eq!(v.kind.to_bits() & 0xf, 8);
        assert_eq!((v.kind.to_bits() >> 4) & 0xff, 100);
        assert_eq!((v.kind.to_bits() >> 12) & 0xff, 200);
        // second vertex: qx = 0.5 => pos.x = -1 + 0.5 * half.x = -0.5
        assert!((p.verts[1].pos[0] + 0.5).abs() < 1e-3);
        assert_eq!(p.verts[1].normal, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn parses_v1() {
        let d = parse_vcar(&model(1)).unwrap();
        let v = &d.parts[0].verts[0];
        assert!((v.kind - 0.85).abs() < 1e-6);
        assert_eq!(v.color, [1.0, 128.0 / 255.0, 0.0, 1.0]);
    }

    #[test]
    fn ground_lift_puts_lowest_wheel_on_ground() {
        let v = |y: f32| Vertex {
            pos: [0.0, y, 0.0],
            normal: [0.0, 1.0, 0.0],
            color: [1.0; 4],
            uv: [0.0; 2],
            kind: 0.0,
        };
        let part = |verts: Vec<Vertex>, pivot: Vec3| CarPart { verts, indices: vec![], pivot };
        let d = CarData {
            parts: vec![
                part(vec![v(0.02), v(1.2)], Vec3::ZERO),
                part(vec![v(0.0)], Vec3::ZERO),
                part(vec![v(-0.3), v(0.36)], Vec3::new(0.8, 0.33, 1.3)),
                part(vec![v(-0.35), v(0.31)], Vec3::new(-0.8, 0.33, 1.3)),
                part(vec![v(-0.1)], Vec3::new(0.8, 0.33, -1.3)),
                part(vec![v(-0.1)], Vec3::new(-0.8, 0.33, -1.3)),
            ],
        };
        // Lowest wheel bottom = 0.33 - 0.35 = -0.02.
        assert!((d.ground_lift() - 0.02).abs() < 1e-6);
        assert!((d.wheel_radius(0) - 0.33).abs() < 1e-5);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_vcar(b"nope").unwrap_err().contains("magic"));
        assert!(parse_vcar(b"VCAR").unwrap_err().contains("truncated"));
        let mut m = model(2);
        m[4..8].copy_from_slice(&7u32.to_le_bytes());
        assert!(parse_vcar(&m).unwrap_err().contains("version"));
        let mut m = model(2);
        m[8..12].copy_from_slice(&5u32.to_le_bytes());
        assert!(parse_vcar(&m).unwrap_err().contains("part count"));
        let short = &model(2)[..100];
        assert!(parse_vcar(short).is_err());
    }
}
