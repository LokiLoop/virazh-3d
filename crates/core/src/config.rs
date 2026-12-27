//! User audio settings persisted by the frontend as JSON.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub music: bool,
    pub sfx: bool,
    pub muted: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music: true,
            sfx: true,
            muted: false,
        }
    }
}

impl Settings {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"music\":{},\"sfx\":{},\"muted\":{}}}",
            self.music, self.sfx, self.muted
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
        out
    }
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
        let s = Settings { music: false, sfx: true, muted: true };
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn tolerant_parse() {
        assert_eq!(Settings::from_json(""), Settings::default());
        assert_eq!(Settings::from_json("garbage"), Settings::default());
        let s = Settings::from_json("{ \"muted\" : true, \"music\": 1, \"sfx\":false }");
        assert_eq!(s, Settings { music: true, sfx: false, muted: true });
    }
}
