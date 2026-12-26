//! Sculta-authored prop library (.vprop pack parsed from `props.bin`, built by
//! `scripts/build_sculta.py`). Models are baked with linear vertex colours and
//! shader kinds: -9 PBR, -10 glass, -11 emissive; vertices with colour alpha
//! below 0.5 are facade-tintable.

use crate::mesh::Vertex;
use std::sync::Mutex;

pub struct PropModel {
    pub name: String,
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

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
        if ver != 1 {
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
            if nv == 0 || nv > 2_000_000 || ni > 6_000_000 {
                return Err(format!("prop {name}: unreasonable sizes"));
            }
            let raw = c.take(nv * 52)?;
            let mut verts = Vec::with_capacity(nv);
            for i in 0..nv {
                let f = |o: usize| -> f32 {
                    let b = &raw[i * 52 + o * 4..i * 52 + o * 4 + 4];
                    f32::from_le_bytes([b[0], b[1], b[2], b[3]])
                };
                verts.push(Vertex {
                    pos: [f(0), f(1), f(2)],
                    normal: [f(3), f(4), f(5)],
                    color: [f(6), f(7), f(8), f(9)],
                    uv: [f(10), f(11)],
                    kind: f(12),
                });
            }
            let ib = c.take(ni * 4)?;
            let mut idx = Vec::with_capacity(ni);
            for i in 0..ni {
                let b = &ib[i * 4..i * 4 + 4];
                let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                if v as usize >= nv {
                    return Err(format!("prop {name}: index out of range"));
                }
                idx.push(v);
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
