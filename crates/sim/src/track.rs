//! Procedural 3D track in track-space coordinates.
//!
//! `s` = distance along the road parameter (metres), `d` = lateral offset
//! (positive = screen-right / driver's right), world forward is +Z.

use crate::theme::Theme;
use glam::Vec3;

pub const ROAD_HALF: f32 = 7.5;
pub const TRACK_LEN: f32 = 2400.0;
pub const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
pub const MAP_COUNT: usize = 11;

#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub s0: f32,
    pub len: f32,
    pub height: f32,
}

impl Ramp {
    pub fn s1(&self) -> f32 {
        self.s0 + self.len
    }

    /// Height of the kicker at `s` (0 outside the ramp). Drops to zero sharply at `s1`.
    pub fn height_at(&self, s: f32) -> f32 {
        if s >= self.s0 && s < self.s1() {
            self.height * (s - self.s0) / self.len
        } else {
            0.0
        }
    }

    pub fn slope(&self) -> f32 {
        self.height / self.len
    }
}

#[derive(Clone, Debug)]
pub struct Track {
    pub id: usize,
    pub name: &'static str,
    pub tagline: &'static str,
    pub length: f32,
    pub half_width: f32,
    pub ramps: Vec<Ramp>,
    pub theme: Theme,
    waves: [(f32, f32, f32); 3], // lat: amp, freq, phase
    hill: (f32, f32, f32),       // elev: amp, freq, phase
    hill2: (f32, f32, f32),
    bank: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub pos: Vec3,
    pub tangent: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub bank: f32,
    pub curvature: f32,
}

struct Spec {
    name: &'static str,
    tagline: &'static str,
    length: f32,
    half: f32,
    bank: f32,
    waves: [(f32, f32, f32); 3],
    hill: (f32, f32, f32),
    hill2: (f32, f32, f32),
    ramps: &'static [(f32, f32, f32)], // s0 fraction, len, height
}

const SPECS: [Spec; MAP_COUNT] = [
    Spec {
        name: "Закатное побережье",
        tagline: "Классический спринт вдоль океана на закате",
        length: 2400.0,
        half: 7.5,
        bank: 26.0,
        waves: [(15.0, 1.0 / 115.0, 0.35), (4.6, 1.0 / 49.0, 1.7), (2.0, 1.0 / 27.0, 0.5)],
        hill: (2.4, 1.0 / 95.0, 0.4),
        hill2: (0.7, 1.0 / 31.0, 2.1),
        ramps: &[(0.2167, 15.0, 1.7), (0.4917, 16.0, 1.9), (0.7750, 15.0, 1.7)],
    },
    Spec {
        name: "Неоновый каньон",
        tagline: "Ночной мегаполис, мокрый асфальт и неон",
        length: 2300.0,
        half: 7.0,
        bank: 30.0,
        waves: [(9.0, 1.0 / 70.0, 0.2), (3.8, 1.0 / 33.0, 2.3), (1.4, 1.0 / 19.0, 0.8)],
        hill: (1.2, 1.0 / 80.0, 1.0),
        hill2: (0.4, 1.0 / 25.0, 0.3),
        ramps: &[(0.187, 14.0, 1.7), (0.457, 15.0, 1.9), (0.730, 14.0, 1.8)],
    },
    Spec {
        name: "Ледяной серпантин",
        tagline: "Крутые виражи среди снежных сосен",
        length: 2600.0,
        half: 7.2,
        bank: 32.0,
        waves: [(19.0, 1.0 / 105.0, 0.1), (7.5, 1.0 / 43.0, 1.2), (2.4, 1.0 / 23.0, 2.6)],
        hill: (4.5, 1.0 / 120.0, 0.7),
        hill2: (1.2, 1.0 / 37.0, 0.2),
        ramps: &[(0.215, 14.0, 1.6), (0.492, 16.0, 1.9), (0.777, 14.0, 1.7)],
    },
    Spec {
        name: "Коралловые отмели",
        tagline: "Бирюзовая лагуна, пальмы и тёплый бриз",
        length: 2200.0,
        half: 7.8,
        bank: 24.0,
        waves: [(13.0, 1.0 / 125.0, 0.8), (5.0, 1.0 / 55.0, 0.4), (1.6, 1.0 / 29.0, 1.9)],
        hill: (1.8, 1.0 / 110.0, 0.15),
        hill2: (0.5, 1.0 / 29.0, 1.4),
        ramps: &[(0.200, 15.0, 1.7), (0.450, 16.0, 1.8), (0.741, 15.0, 1.7)],
    },
    Spec {
        name: "Обсидиановые дюны",
        tagline: "Барханы, месы и низкое пустынное солнце",
        length: 2700.0,
        half: 8.0,
        bank: 22.0,
        waves: [(22.0, 1.0 / 160.0, 0.6), (8.0, 1.0 / 62.0, 2.0), (2.6, 1.0 / 31.0, 0.9)],
        hill: (5.5, 1.0 / 140.0, 0.3),
        hill2: (1.4, 1.0 / 43.0, 1.8),
        ramps: &[(0.185, 16.0, 1.9), (0.415, 17.0, 2.1), (0.648, 16.0, 2.0), (0.837, 14.0, 1.6)],
    },
    Spec {
        name: "Гроза на мысе",
        tagline: "Ливень, молнии и скалистые утёсы",
        length: 2800.0,
        half: 7.3,
        bank: 30.0,
        waves: [(17.0, 1.0 / 98.0, 1.5), (6.5, 1.0 / 41.0, 0.7), (2.2, 1.0 / 21.0, 2.4)],
        hill: (3.6, 1.0 / 105.0, 1.2),
        hill2: (1.0, 1.0 / 33.0, 0.6),
        ramps: &[(0.207, 15.0, 1.8), (0.471, 16.0, 2.0), (0.764, 15.0, 1.9)],
    },
    Spec {
        name: "Аметистовые пустоши",
        tagline: "Сияющие кристаллы под северным небом",
        length: 2500.0,
        half: 7.6,
        bank: 28.0,
        waves: [(16.0, 1.0 / 88.0, 2.2), (6.0, 1.0 / 39.0, 0.3), (2.2, 1.0 / 24.0, 1.6)],
        hill: (4.8, 1.0 / 112.0, 0.9),
        hill2: (1.3, 1.0 / 35.0, 2.7),
        ramps: &[(0.192, 14.0, 1.8), (0.452, 15.0, 2.0), (0.724, 15.0, 1.9)],
    },
    Spec {
        name: "Гавань Цереры",
        tagline: "Краны, контейнеры и рассвет над портом",
        length: 2450.0,
        half: 7.4,
        bank: 27.0,
        waves: [(10.0, 1.0 / 78.0, 1.1), (4.2, 1.0 / 38.0, 2.8), (1.8, 1.0 / 22.0, 0.5)],
        hill: (1.0, 1.0 / 90.0, 0.2),
        hill2: (0.35, 1.0 / 28.0, 1.5),
        ramps: &[(0.188, 15.0, 1.7), (0.449, 16.0, 1.9), (0.731, 15.0, 1.8)],
    },
    Spec {
        name: "Кремниевые сопки",
        tagline: "Зелёные холмы, турбины и солнечные панели",
        length: 2650.0,
        half: 7.6,
        bank: 26.0,
        waves: [(18.0, 1.0 / 135.0, 0.4), (6.5, 1.0 / 52.0, 1.6), (2.2, 1.0 / 26.0, 0.2)],
        hill: (6.0, 1.0 / 130.0, 0.5),
        hill2: (1.6, 1.0 / 41.0, 2.2),
        ramps: &[(0.200, 15.0, 1.8), (0.457, 16.0, 1.9), (0.736, 15.0, 1.8)],
    },
    Spec {
        name: "Изумрудный разлом",
        tagline: "Туманный лес, плотные сосны и мшистые скалы",
        length: 2550.0,
        half: 7.0,
        bank: 30.0,
        waves: [(14.0, 1.0 / 82.0, 1.9), (6.0, 1.0 / 36.0, 0.9), (2.0, 1.0 / 21.0, 2.7)],
        hill: (3.8, 1.0 / 100.0, 1.4),
        hill2: (1.1, 1.0 / 32.0, 0.1),
        ramps: &[(0.196, 14.0, 1.7), (0.455, 15.0, 1.9), (0.722, 15.0, 1.8)],
    },
    Spec {
        name: "Полярный шторм",
        tagline: "Полярная ночь, сияние и длинные дуги",
        length: 2900.0,
        half: 7.8,
        bank: 28.0,
        waves: [(20.0, 1.0 / 150.0, 2.5), (7.0, 1.0 / 58.0, 0.6), (2.4, 1.0 / 28.0, 1.7)],
        hill: (5.2, 1.0 / 150.0, 1.1),
        hill2: (1.5, 1.0 / 45.0, 2.9),
        ramps: &[(0.214, 16.0, 1.9), (0.455, 18.0, 2.2), (0.710, 18.0, 2.2), (0.876, 14.0, 1.7)],
    },
];

impl Track {
    pub fn map(id: usize) -> Self {
        let id = id % MAP_COUNT;
        let s = &SPECS[id];
        Self {
            id,
            name: s.name,
            tagline: s.tagline,
            length: s.length,
            half_width: s.half,
            ramps: s
                .ramps
                .iter()
                .map(|&(f, len, height)| Ramp { s0: f * s.length, len, height })
                .collect(),
            theme: Theme::preset(id),
            waves: s.waves,
            hill: s.hill,
            hill2: s.hill2,
            bank: s.bank,
        }
    }

    /// Default sunset-coast circuit.
    pub fn coast() -> Self {
        Self::map(0)
    }

    /// Lateral position of the centreline in track-right coordinates (+ = screen right).
    fn lat(&self, s: f32) -> f32 {
        self.waves.iter().map(|(a, f, p)| a * (s * f + p).sin()).sum()
    }

    fn lat_d(&self, s: f32) -> f32 {
        self.waves.iter().map(|(a, f, p)| a * f * (s * f + p).cos()).sum()
    }

    fn lat_dd(&self, s: f32) -> f32 {
        self.waves
            .iter()
            .map(|(a, f, p)| -a * f * f * (s * f + p).sin())
            .sum()
    }

    fn elev(&self, s: f32) -> f32 {
        let (a, f, p) = self.hill;
        let (a2, f2, p2) = self.hill2;
        a * (s * f + p).sin() + a2 * (s * f2 + p2).sin()
    }

    fn elev_d(&self, s: f32) -> f32 {
        let (a, f, p) = self.hill;
        let (a2, f2, p2) = self.hill2;
        a * f * (s * f + p).cos() + a2 * f2 * (s * f2 + p2).cos()
    }

    /// Extra road height from kickers (ramps). The car uses this as ground height.
    pub fn ramp_height(&self, s: f32) -> f32 {
        self.ramps.iter().map(|r| r.height_at(s)).sum()
    }

    /// World position of the centreline (without ramp offset).
    pub fn center(&self, s: f32) -> Vec3 {
        Vec3::new(-self.lat(s), self.elev(s), s)
    }

    pub fn frame(&self, s: f32) -> Frame {
        let dx = self.lat_d(s);
        let dy = self.elev_d(s);
        let tangent = Vec3::new(-dx, dy, 1.0).normalize();
        let right0 = tangent.cross(WORLD_UP).normalize();
        let up0 = right0.cross(tangent).normalize();
        let curvature = self.lat_dd(s) / (1.0 + dx * dx).powf(1.5);
        let bank = (curvature * self.bank).clamp(-0.22, 0.22);
        let (sb, cb) = bank.sin_cos();
        let right = right0 * cb - up0 * sb;
        let up = right0 * sb + up0 * cb;
        Frame {
            pos: Vec3::new(-self.lat(s), self.elev(s), s),
            tangent,
            right,
            up,
            bank,
            curvature,
        }
    }

    /// Road-surface point at (s, d), excluding ramp height.
    pub fn point(&self, s: f32, d: f32) -> Vec3 {
        let f = self.frame(s);
        f.pos + f.right * d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_frame_is_orthonormal() {
        let t = Track::coast();
        for i in 0..50 {
            let s = i as f32 * 47.0;
            let f = t.frame(s);
            assert!((f.tangent.length() - 1.0).abs() < 1e-4);
            assert!((f.right.length() - 1.0).abs() < 1e-4);
            assert!((f.up.length() - 1.0).abs() < 1e-4);
            assert!(f.tangent.dot(f.right).abs() < 1e-3);
            assert!(f.tangent.dot(f.up).abs() < 1e-3);
            assert!(f.right.dot(f.up).abs() < 1e-3);
            assert!(f.tangent.z > 0.8);
        }
    }

    #[test]
    fn right_vector_points_screen_right() {
        let t = Track::coast();
        let f = t.frame(0.0);
        // Camera looks along +Z; screen-right is -X.
        assert!(f.right.x < -0.5);
        assert!(f.right.y.abs() < 0.25);
    }

    #[test]
    fn ramp_rises_then_drops() {
        let t = Track::coast();
        let r = t.ramps[0];
        assert_eq!(t.ramp_height(r.s0 - 1.0), 0.0);
        assert!((t.ramp_height(r.s0 + r.len * 0.5) - r.height * 0.5).abs() < 1e-4);
        assert!((t.ramp_height(r.s1() - 0.01) - r.height).abs() < 0.01);
        assert_eq!(t.ramp_height(r.s1()), 0.0);
    }

    #[test]
    fn center_advances_along_z() {
        let t = Track::coast();
        let a = t.center(100.0);
        let b = t.center(101.0);
        assert!((b.z - a.z - 1.0).abs() < 1e-4);
    }

    #[test]
    fn all_maps_are_valid_and_unique() {
        let mut names = std::collections::HashSet::new();
        let mut lengths = std::collections::HashSet::new();
        let mut biomes = std::collections::HashSet::new();
        for id in 0..MAP_COUNT {
            let t = Track::map(id);
            assert_eq!(t.id, id);
            assert!(names.insert(t.name), "duplicate name {}", t.name);
            assert!(lengths.insert(t.length as i32), "duplicate length {}", t.length);
            biomes.insert(t.theme.biome.key());
            assert!(t.length >= 2100.0 && t.length <= 3000.0);
            assert!(!t.ramps.is_empty());
            for r in &t.ramps {
                assert!(r.s0 > 100.0 && r.s1() < t.length - 100.0, "ramp out of bounds on map {id}");
                for other in &t.ramps {
                    if !std::ptr::eq(r, other) {
                        assert!(r.s1() + 50.0 < other.s0 || other.s1() + 50.0 < r.s0, "ramps overlap on map {id}");
                    }
                }
            }
            for i in 0..40 {
                let s = i as f32 / 39.0 * t.length;
                let f = t.frame(s);
                assert!(f.tangent.z > 0.8, "map {id} too twisty at {s}");
                assert!(f.bank.abs() <= 0.2201);
            }
        }
        assert_eq!(names.len(), MAP_COUNT);
        assert!(biomes.len() >= 8);
        assert_eq!(Track::map(MAP_COUNT).id, 0);
    }
}
