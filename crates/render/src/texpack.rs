//! CC0 PBR detail tiles fetched at runtime (`assets/tex/detail.bin`), built by
//! `scripts/build_detail_tex.py`. Each layer is RGBA8: RG = tangent normal XY,
//! B = roughness, A = albedo luminance detail centred at 0.5.
//! Layers: 0 asphalt, 1 brick wall, 2 ground, 3 stone/concrete (fallback: neutral).

use std::sync::Mutex;

#[derive(Debug)]
pub struct TexLayer {
    pub data: Vec<u8>,
}

pub struct TexPack {
    pub w: u32,
    pub h: u32,
    pub layers: Vec<TexLayer>,
}

static PACK: Mutex<Option<TexPack>> = Mutex::new(None);

fn u32le(d: &[u8], p: usize) -> Option<u32> {
    d.get(p..p + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn set_pack(data: &[u8]) -> Result<u32, String> {
    if data.get(0..4) != Some(b"VTEX") {
        return Err("bad texpack magic".into());
    }
    let ver = u32le(data, 4).ok_or("texpack truncated")?;
    if ver != 1 {
        return Err(format!("unsupported texpack version {ver}"));
    }
    let count = u32le(data, 8).ok_or("texpack truncated")? as usize;
    if count == 0 || count > 16 {
        return Err("texpack layer count out of range".into());
    }
    let w = u32le(data, 12).ok_or("texpack truncated")?;
    let h = u32le(data, 16).ok_or("texpack truncated")?;
    if w == 0 || h == 0 || w > 1024 || h > 1024 || !w.is_power_of_two() || !h.is_power_of_two() || w != h {
        return Err(format!("bad texpack size {w}x{h}"));
    }
    let sz = (w * h * 4) as usize;
    let mut layers = Vec::with_capacity(count);
    for i in 0..count {
        let off = 20 + i * sz;
        let slice = data.get(off..off + sz).ok_or("texpack truncated")?;
        layers.push(TexLayer { data: slice.to_vec() });
    }
    *PACK.lock().map_err(|_| "texpack lock")? = Some(TexPack { w, h, layers });
    Ok(count as u32)
}

/// Takes the loaded pack (or a neutral 1x1 fallback when none was fetched).
pub fn take_pack() -> (u32, u32, Vec<Vec<u8>>) {
    if let Some(p) = PACK.lock().ok().and_then(|mut g| g.take()) {
        let mut layers: Vec<Vec<u8>> = p.layers.into_iter().map(|l| l.data).collect();
        let neutral = vec![128u8; (p.w * p.h * 4) as usize];
        while layers.len() < 4 {
            layers.push(neutral.clone());
        }
        return (p.w, p.h, layers);
    }
    (1, 1, vec![vec![128, 128, 128, 128]; 4])
}
