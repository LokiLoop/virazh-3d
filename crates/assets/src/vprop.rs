//! Sculta-authored prop library (.vprop pack parsed from `props.bin`, built by
//! `scripts/build_sculta.py`). Models are baked with linear vertex colours and
//! shader kinds: -9 PBR, -10 glass, -11 emissive; vertices with colour alpha
//! below 0.5 are facade-tintable.

use crate::Vertex;
use std::sync::Mutex;

#[derive(Debug)]
pub struct PropModel {
    pub name: String,
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

#[derive(Debug)]
pub struct PropLib {
    pub models: Vec<PropModel>,
}

static LIB: Mutex<Option<PropLib>> = Mutex::new(None);

impl PropLib {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let mut c = Reader { d: data, p: 0 };
        if c.take(4)? != b"VPRP" {
            return Err("bad props magic".into());
        }
        let ver = c.u32()?;
        if ver != 2 {
            return Err(format!("unsupported props version {ver}"));
        }
        let count = c.u32()? as usize;
        if count > 256 {
            return Err("props count too large".into());
        }
        let mut models = Vec::with_capacity(count);
        for _ in 0..count {
            let nlen = c.u16()? as usize;
            if nlen == 0 || nlen > 64 {
                return Err("bad prop name length".into());
            }
            let name = std::str::from_utf8(c.take(nlen)?).map_err(|_| "bad prop name".to_string())?.to_string();
            let nv = c.u32()? as usize;
            let ni = c.u32()? as usize;
            if nv == 0 || nv > 65535 || ni > 6_000_000 {
                return Err(format!("prop {name}: unreasonable sizes"));
            }
            let min = [c.f32()?, c.f32()?, c.f32()?];
            let size = [c.f32()?, c.f32()?, c.f32()?];
            let scale = [size[0] / 65535.0, size[1] / 65535.0, size[2] / 65535.0];
            let raw = c.take(nv * 16)?;
            let mut verts = Vec::with_capacity(nv);
            for b in raw.chunks_exact(16) {
                let q = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as f32;
                verts.push(Vertex {
                    pos: [
                        min[0] + q(0) * scale[0],
                        min[1] + q(2) * scale[1],
                        min[2] + q(4) * scale[2],
                    ],
                    normal: [b[6] as i8 as f32 / 127.0, b[7] as i8 as f32 / 127.0, b[8] as i8 as f32 / 127.0],
                    color: [b[9] as f32 / 255.0, b[10] as f32 / 255.0, b[11] as f32 / 255.0, b[12] as f32 / 255.0],
                    uv: [b[13] as f32 / 255.0, b[14] as f32 / 255.0],
                    kind: b[15] as i8 as f32,
                });
            }
            let ib = c.take(ni * 2)?;
            let mut idx = Vec::with_capacity(ni);
            for b in ib.chunks_exact(2) {
                let v = u16::from_le_bytes([b[0], b[1]]) as usize;
                if v >= nv {
                    return Err(format!("prop {name}: index out of range"));
                }
                idx.push(v as u32);
            }
            models.push(PropModel { name, verts, idx });
        }
        Ok(Self { models })
    }

    pub fn get(&self, name: &str) -> Option<&PropModel> {
        self.models.iter().find(|m| m.name == name)
    }
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.p.checked_add(n).map_or(true, |e| e > self.d.len()) {
            return Err("props.bin truncated".into());
        }
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> Result<f32, String> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// Replaces the global prop library with the contents of a `.vprop` pack.
pub fn set_props(bytes: &[u8]) -> Result<usize, String> {
    let lib = PropLib::parse(bytes)?;
    let n = lib.models.len();
    *LIB.lock().map_err(|_| "props lock poisoned".to_string())? = Some(lib);
    Ok(n)
}

/// Runs `f` with a model from the installed library, if present.
pub fn with_model<R>(name: &str, f: impl FnOnce(&PropModel) -> R) -> Option<R> {
    let guard = LIB.lock().ok()?;
    let lib = guard.as_ref()?;
    lib.get(name).map(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(models: &[(&str, Vec<(u16, [u8; 14])>, Vec<u16>)], ver: u32) -> Vec<u8> {
        let mut d = b"VPRP".to_vec();
        d.extend_from_slice(&ver.to_le_bytes());
        d.extend_from_slice(&(models.len() as u32).to_le_bytes());
        for (name, verts, idx) in models {
            d.extend_from_slice(&(name.len() as u16).to_le_bytes());
            d.extend_from_slice(name.as_bytes());
            d.extend_from_slice(&(verts.len() as u32).to_le_bytes());
            d.extend_from_slice(&(idx.len() as u32).to_le_bytes());
            for v in [-2.0f32, 0.0, 1.0] { d.extend_from_slice(&v.to_le_bytes()); }
            for v in [4.0f32, 2.0, 3.0] { d.extend_from_slice(&v.to_le_bytes()); }
            for (qx, rest) in verts {
                d.extend_from_slice(&qx.to_le_bytes());
                d.extend_from_slice(rest);
            }
            for i in idx { d.extend_from_slice(&i.to_le_bytes()); }
        }
        d
    }

    fn vtx(qx: u16) -> (u16, [u8; 14]) {
        (qx, [0, 0, 0, 0, 0, 127, 0, 0, 255, 128, 255, 0, 0, 247])
    }

    #[test]
    fn parses_pack() {
        let data = pack(&[("tower", vec![vtx(0), vtx(65535), vtx(32768)], vec![0, 1, 2])], 2);
        let lib = PropLib::parse(&data).unwrap();
        assert_eq!(lib.models.len(), 1);
        let m = lib.get("tower").unwrap();
        assert_eq!(m.verts.len(), 3);
        assert_eq!(m.idx, vec![0, 1, 2]);
        assert!((m.verts[0].pos[0] + 2.0).abs() < 1e-4);
        assert!((m.verts[1].pos[0] - 2.0).abs() < 1e-4);
        assert!((m.verts[2].pos[0]).abs() < 1e-3);
        assert_eq!(m.verts[0].color, [0.0, 1.0, 128.0 / 255.0, 1.0]);
        assert_eq!(m.verts[0].uv, [0.0, 0.0]);
        assert_eq!(m.verts[0].kind, -9.0);
    }

    #[test]
    fn rejects_bad_packs() {
        assert!(PropLib::parse(b"VPRP").is_err());
        assert!(PropLib::parse(&pack(&[], 1)).unwrap_err().contains("version"));
        assert!(PropLib::parse(&pack(&[("", vec![], vec![])], 2)).is_err());
        let bad_idx = pack(&[("a", vec![vtx(0)], vec![1])], 2);
        assert!(PropLib::parse(&bad_idx).unwrap_err().contains("out of range"));
        let trunc = &pack(&[("a", vec![vtx(0), vtx(1), vtx(2)], vec![0, 1, 2])], 2)[..30];
        assert!(PropLib::parse(trunc).is_err());
    }

    #[test]
    fn installs_global_library() {
        assert!(with_model("missing", |m| m.idx.len()).is_none());
        let data = pack(&[("palm", vec![vtx(0), vtx(65535), vtx(1000)], vec![0, 1, 2])], 2);
        assert_eq!(set_props(&data).unwrap(), 1);
        assert_eq!(with_model("palm", |m| m.verts.len()), Some(3));
        assert!(set_props(b"bad").is_err());
        assert_eq!(with_model("palm", |m| m.verts.len()), Some(3));
    }
}
