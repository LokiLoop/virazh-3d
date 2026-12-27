//! User audio settings persisted by the frontend as JSON.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub music: bool,
    pub sfx: bool,
    pub muted: bool,
    /// Music volume, 0..=100.
    pub music_vol: u8,
    /// Sound effects volume, 0..=100.
    pub sfx_vol: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music: true,
            sfx: true,
            muted: false,
            music_vol: 100,
            sfx_vol: 100,
        }
    }
}

impl Settings {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"music\":{},\"sfx\":{},\"muted\":{},\"music_vol\":{},\"sfx_vol\":{}}}",
            self.music, self.sfx, self.muted, self.music_vol, self.sfx_vol
        )
    }

    /// Tolerant parser: missing or malformed fields fall back to defaults.
    pub fn from_json(s: &str) -> Self {
        let mut out = Self::default();
        for (key, slot) in [("music", &mut out.music), ("sfx", &mut out.sfx), ("muted", &mut out.muted)] {
            if let Some(v) = bool_field(s, key) {
                *slot = v;
            }
        }
        if let Some(v) = u8_field(s, "music_vol") {
            out.music_vol = v.min(100);
        }
        if let Some(v) = u8_field(s, "sfx_vol") {
            out.sfx_vol = v.min(100);
        }
        out
    }
}

fn u8_field(s: &str, key: &str) -> Option<u8> {
    let pat = format!("\"{key}\"");
    let i = s.find(&pat)? + pat.len();
    let rest = s[i..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u32>().ok().map(|v| v.min(255) as u8)
}

fn bool_field(s: &str, key: &str) -> Option<bool> {
    let pat = format!("\"{key}\"");
    let i = s.find(&pat)? + pat.len();
    let rest = s[i..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let s = Settings { music: false, sfx: true, muted: true, music_vol: 35, sfx_vol: 80 };
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn tolerant_parse() {
        assert_eq!(Settings::from_json(""), Settings::default());
        assert_eq!(Settings::from_json("garbage"), Settings::default());
        let s = Settings::from_json("{ \"muted\" : true, \"music\": 1, \"sfx\":false }");
        assert_eq!(s, Settings { music: true, sfx: false, muted: true, music_vol: 100, sfx_vol: 100 });
        let v = Settings::from_json("{\"music_vol\":250,\"sfx_vol\":42}");
        assert_eq!((v.music_vol, v.sfx_vol), (100, 42));
        let bad = Settings::from_json("{\"music_vol\":\"x\",\"sfx_vol\":-5}");
        assert_eq!((bad.music_vol, bad.sfx_vol), (100, 100));
    }
}
