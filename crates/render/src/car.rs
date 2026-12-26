//! Parser for the compact `.vcar` car model format produced by `scripts/build_cars.py`.

use crate::mesh::Vertex;
use glam::Vec3;

pub const PART_COUNT: usize = 6;

pub struct CarPart {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub pivot: Vec3,
}

pub struct CarData {
    pub parts: Vec<CarPart>,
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
