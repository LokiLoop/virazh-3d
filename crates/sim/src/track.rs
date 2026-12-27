//! Procedural 3D track in track-space coordinates.
//!
//! `s` = distance along the road parameter (metres), `d` = lateral offset
//! (positive = screen-right / driver's right), world forward is +Z.

use crate::theme::Theme;
use glam::Vec3;

pub const ROAD_HALF: f32 = 7.5;
pub const TRACK_LEN: f32 = 2400.0;
pub const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
pub const MAP_COUNT: usize = 23;

const TAU: f32 = std::f32::consts::TAU;
const LUT_N: usize = 1024;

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
    /// Radial harmonics of the closed loop: (amplitude, phase) for modes 2, 3, 4.
    rho: [(f32, f32); 3],
    /// Scale of the unit-radius loop so that arc length equals `length`.
    radius: f32,
    /// Arc-length LUT: `arc[j]` = distance at theta = j * TAU / LUT_N.
    arc: Vec<f32>,
    hill: (f32, f32, f32),  // elev: amp, freq (whole cycles per lap), phase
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
    Spec {
        name: "Альпы",
        tagline: "Серпантин среди снежных вершин и солнечных долин",
        length: 2580.0,
        half: 7.1,
        bank: 33.0,
        waves: [(21.0, 1.0 / 130.0, 0.5), (7.8, 1.0 / 46.0, 1.1), (2.5, 1.0 / 24.0, 2.2)],
        hill: (6.0, 1.0 / 135.0, 0.7),
        hill2: (1.5, 1.0 / 40.0, 0.4),
        ramps: &[(0.190, 15.0, 1.8), (0.470, 16.0, 1.9), (0.760, 15.0, 1.8)],
    },
    Spec {
        name: "Барселона",
        tagline: "Городские бульвары, мозаика Гауди и тёплое море",
        length: 2350.0,
        half: 7.4,
        bank: 28.0,
        waves: [(11.0, 1.0 / 84.0, 0.3), (4.8, 1.0 / 38.0, 2.1), (1.8, 1.0 / 22.0, 0.9)],
        hill: (1.4, 1.0 / 85.0, 0.9),
        hill2: (0.5, 1.0 / 29.0, 1.7),
        ramps: &[(0.200, 14.0, 1.7), (0.458, 15.0, 1.8), (0.735, 14.0, 1.7)],
    },
    Spec {
        name: "Китайская стена",
        tagline: "Древние стены, изумрудные горы и крутые подъёмы",
        length: 2750.0,
        half: 7.2,
        bank: 34.0,
        waves: [(19.0, 1.0 / 110.0, 1.6), (7.0, 1.0 / 48.0, 0.4), (2.3, 1.0 / 25.0, 1.3)],
        hill: (5.8, 1.0 / 128.0, 1.2),
        hill2: (1.4, 1.0 / 38.0, 2.4),
        ramps: &[(0.195, 15.0, 1.8), (0.440, 16.0, 2.0), (0.700, 16.0, 2.0), (0.870, 14.0, 1.7)],
    },
    Spec {
        name: "Дубай",
        tagline: "Небоскрёбы, барханы и ночные огни Залива",
        length: 2720.0,
        half: 7.8,
        bank: 25.0,
        waves: [(20.0, 1.0 / 145.0, 2.3), (7.2, 1.0 / 52.0, 0.8), (2.4, 1.0 / 27.0, 2.8)],
        hill: (4.0, 1.0 / 125.0, 0.2),
        hill2: (1.1, 1.0 / 36.0, 1.1),
        ramps: &[(0.180, 16.0, 1.9), (0.420, 17.0, 2.1), (0.660, 16.0, 2.0), (0.850, 14.0, 1.7)],
    },
    Spec {
        name: "Французская Гвиана",
        tagline: "Тропические джунгли, ливень и старые форты",
        length: 2420.0,
        half: 7.0,
        bank: 31.0,
        waves: [(13.0, 1.0 / 90.0, 1.2), (6.2, 1.0 / 40.0, 2.6), (2.1, 1.0 / 23.0, 0.6)],
        hill: (3.2, 1.0 / 100.0, 1.8),
        hill2: (0.9, 1.0 / 32.0, 0.5),
        ramps: &[(0.205, 14.0, 1.7), (0.465, 15.0, 1.9), (0.740, 14.0, 1.8)],
    },
    Spec {
        name: "Исландия",
        tagline: "Ледники, гейзеры и полярное сияние над лавой",
        length: 2960.0,
        half: 7.6,
        bank: 27.0,
        waves: [(22.0, 1.0 / 155.0, 2.9), (7.6, 1.0 / 60.0, 1.4), (2.5, 1.0 / 29.0, 0.3)],
        hill: (5.0, 1.0 / 146.0, 1.6),
        hill2: (1.6, 1.0 / 43.0, 0.8),
        ramps: &[(0.210, 16.0, 1.9), (0.460, 18.0, 2.1), (0.705, 17.0, 2.1), (0.875, 14.0, 1.7)],
    },
    Spec {
        name: "Лондон",
        tagline: "Мокрый асфальт, туман и огни Сити",
        length: 2260.0,
        half: 7.3,
        bank: 29.0,
        waves: [(9.5, 1.0 / 75.0, 2.0), (4.4, 1.0 / 35.0, 0.6), (1.7, 1.0 / 21.0, 1.5)],
        hill: (1.1, 1.0 / 80.0, 1.3),
        hill2: (0.4, 1.0 / 27.0, 2.2),
        ramps: &[(0.200, 14.0, 1.7), (0.470, 15.0, 1.8), (0.745, 14.0, 1.7)],
    },
    Spec {
        name: "Монако",
        tagline: "Княжество у моря: шиканы, тоннель и яхты",
        length: 2160.0,
        half: 7.0,
        bank: 32.0,
        waves: [(12.0, 1.0 / 80.0, 1.4), (5.6, 1.0 / 36.0, 2.2), (2.0, 1.0 / 20.0, 0.1)],
        hill: (1.6, 1.0 / 90.0, 0.6),
        hill2: (0.55, 1.0 / 30.0, 1.9),
        ramps: &[(0.210, 13.0, 1.6), (0.480, 14.0, 1.8), (0.760, 13.0, 1.7)],
    },
    Spec {
        name: "Невада",
        tagline: "Солёные равнины, кактусы и закат над пустыней",
        length: 2680.0,
        half: 7.9,
        bank: 23.0,
        waves: [(21.0, 1.0 / 140.0, 1.3), (7.4, 1.0 / 56.0, 2.4), (2.4, 1.0 / 28.0, 1.1)],
        hill: (4.6, 1.0 / 120.0, 2.0),
        hill2: (1.3, 1.0 / 39.0, 0.9),
        ramps: &[(0.185, 16.0, 1.9), (0.430, 17.0, 2.1), (0.680, 16.0, 2.0), (0.860, 14.0, 1.6)],
    },
    Spec {
        name: "Порт Сан-Диего",
        tagline: "Тихоокеанский порт, мосты и закатный бриз",
        length: 2520.0,
        half: 7.5,
        bank: 27.0,
        waves: [(14.0, 1.0 / 95.0, 0.7), (5.4, 1.0 / 42.0, 1.8), (1.9, 1.0 / 24.0, 2.5)],
        hill: (1.8, 1.0 / 95.0, 1.1),
        hill2: (0.6, 1.0 / 31.0, 0.3),
        ramps: &[(0.200, 15.0, 1.8), (0.460, 16.0, 1.9), (0.735, 15.0, 1.8)],
    },
    Spec {
        name: "Венеция",
        tagline: "Каналы, мосты и гондолы в лучах заката",
        length: 2480.0,
        half: 7.2,
        bank: 30.0,
        waves: [(15.0, 1.0 / 100.0, 2.4), (6.0, 1.0 / 44.0, 0.5), (2.0, 1.0 / 25.0, 1.8)],
        hill: (2.2, 1.0 / 98.0, 1.5),
        hill2: (0.7, 1.0 / 33.0, 2.6),
        ramps: &[(0.200, 14.0, 1.7), (0.460, 15.0, 1.8), (0.730, 15.0, 1.8)],
    },
    Spec {
        name: "Токио",
        tagline: "Неоновые улицы, скоростное шоссе и ночной мегаполис",
        length: 2840.0,
        half: 7.7,
        bank: 28.0,
        waves: [(18.0, 1.0 / 125.0, 0.9), (6.8, 1.0 / 50.0, 2.0), (2.3, 1.0 / 26.0, 0.7)],
        hill: (3.4, 1.0 / 110.0, 0.4),
        hill2: (1.0, 1.0 / 35.0, 1.4),
        ramps: &[(0.190, 15.0, 1.8), (0.440, 16.0, 2.0), (0.690, 16.0, 2.0), (0.865, 14.0, 1.7)],
    },
];

impl Track {
    pub fn map(id: usize) -> Self {
        let id = id % MAP_COUNT;
        let s = &SPECS[id];
        let length = s.length;
        // Whole cycles per lap keep elevation periodic across the s = L seam.
        let periodic = |(a, f, p): (f32, f32, f32)| {
            let k = (f * length / TAU).round().max(1.0);
            (a, k * TAU / length, p)
        };
        let head = [(2.0, s.waves[0]), (3.0, s.waves[1]), (4.0, s.waves[2])];
        let rho = head.map(|(mode, (amp, _, phase))| {
            let norm = match mode as usize {
                2 => amp / 22.0 * 0.20,
                3 => amp / 8.0 * 0.11,
                _ => amp / 2.6 * 0.05,
            };
            (norm, phase)
        });
        let mut t = Self {
            id,
            name: s.name,
            tagline: s.tagline,
            length,
            half_width: s.half,
            ramps: s
                .ramps
                .iter()
                .map(|&(f, len, height)| Ramp { s0: f * length, len, height })
                .collect(),
            theme: Theme::preset(id),
            rho,
            radius: 1.0,
            arc: Vec::new(),
            hill: periodic(s.hill),
            hill2: periodic(s.hill2),
            bank: s.bank,
        };
        t.build_lut();
        t
    }

    /// Default sunset-coast circuit.
    pub fn coast() -> Self {
        Self::map(0)
    }

    fn rho(&self, th: f32) -> (f32, f32, f32) {
        let mut r = 1.0;
        let mut dr = 0.0;
        let mut ddr = 0.0;
        for (i, &(a, p)) in self.rho.iter().enumerate() {
            let k = (i + 2) as f32;
            let (s, c) = (k * th + p).sin_cos();
            r += a * c;
            dr -= a * k * s;
            ddr -= a * k * k * c;
        }
        (r, dr, ddr)
    }

    fn build_lut(&mut self) {
        let unit = |th: f32| {
            let r = self.rho(th).0;
            let (s, c) = th.sin_cos();
            (r * s, r * c)
        };
        let mut cum = Vec::with_capacity(LUT_N + 1);
        cum.push(0.0);
        let mut acc = 0.0;
        let mut prev = unit(0.0);
        for j in 1..=LUT_N {
            let th = j as f32 * TAU / LUT_N as f32;
            let p = unit(th);
            let dx = p.0 - prev.0;
            let dz = p.1 - prev.1;
            acc += (dx * dx + dz * dz).sqrt();
            cum.push(acc);
            prev = p;
        }
        self.radius = self.length / acc;
        for v in &mut cum {
            *v *= self.radius;
        }
        cum[LUT_N] = self.length;
        self.arc = cum;
    }

    /// Parameter angle for an arc-length position (wraps around the loop).
    fn theta_at(&self, s: f32) -> f32 {
        let s = s.rem_euclid(self.length);
        let arc = &self.arc;
        let (mut lo, mut hi) = (0usize, LUT_N);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if arc[mid] <= s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let span = arc[hi] - arc[lo];
        let t = if span > 0.0 { (s - arc[lo]) / span } else { 0.0 };
        (lo as f32 + t) * TAU / LUT_N as f32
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
        let s = s.rem_euclid(self.length);
        let th = self.theta_at(s);
        let r = self.radius * self.rho(th).0;
        let (sn, cs) = th.sin_cos();
        Vec3::new(r * sn, self.elev(s), r * cs)
    }

    pub fn frame(&self, s: f32) -> Frame {
        let s = s.rem_euclid(self.length);
        let th = self.theta_at(s);
        let (r, dr, ddr) = self.rho(th);
        let (sn, cs) = th.sin_cos();
        let a = dr * sn + r * cs;
        let b = dr * cs - r * sn;
        let w = (r * r + dr * dr).sqrt().max(1e-6);
        let tx = a / w;
        let tz = b / w;
        let dy = self.elev_d(s);
        let tangent = Vec3::new(tx, dy, tz).normalize();
        let right0 = tangent.cross(WORLD_UP).normalize();
        let up0 = right0.cross(tangent).normalize();
        // Signed curvature (positive = bends toward track-right) of the horizontal path.
        let da = ddr * sn + 2.0 * dr * cs - r * sn;
        let db = ddr * cs - 2.0 * dr * sn - r * cs;
        let dw = dr * (r + ddr) / w;
        let dtx = (da * w - a * dw) / (w * w);
        let dtz = (db * w - b * dw) / (w * w);
        let curvature = (dtx * -tz + dtz * tx) / (self.radius * w);
        let bank = (curvature * self.bank).clamp(-0.22, 0.22);
        let (sb, cb) = bank.sin_cos();
        let right = right0 * cb - up0 * sb;
        let up = right0 * sb + up0 * cb;
        Frame {
            pos: Vec3::new(self.radius * r * sn, self.elev(s), self.radius * r * cs),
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
        for id in 0..MAP_COUNT {
            let t = Track::map(id);
            for i in 0..50 {
                let s = i as f32 / 49.0 * t.length;
                let f = t.frame(s);
                assert!((f.tangent.length() - 1.0).abs() < 1e-4);
                assert!((f.right.length() - 1.0).abs() < 1e-4);
                assert!((f.up.length() - 1.0).abs() < 1e-4);
                assert!(f.tangent.dot(f.right).abs() < 1e-3);
                assert!(f.tangent.dot(f.up).abs() < 1e-3);
                assert!(f.right.dot(f.up).abs() < 1e-3);
                assert!((f.tangent.y - 0.0).abs() < 0.3);
            }
        }
    }

    #[test]
    fn right_vector_points_outward_at_start() {
        let t = Track::coast();
        let f = t.frame(0.0);
        // Start at (0, +R) heading +X, so track-right is outward (+Z).
        assert!(f.tangent.x > 0.9);
        assert!(f.right.z > 0.9);
        assert!(f.right.y.abs() < 0.25);
        assert!(f.pos.z > 200.0);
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
    fn loop_is_closed_and_arc_length_parameterized() {
        for id in 0..MAP_COUNT {
            let t = Track::map(id);
            let f0 = t.frame(0.0);
            let fl = t.frame(t.length);
            assert!((f0.pos - fl.pos).length() < 1e-3, "map {id} position seam");
            assert!((f0.pos - t.center(t.length)).length() < 1e-3);
            assert!(f0.tangent.dot(fl.tangent) > 0.9999, "map {id} tangent seam");
            let near = t.frame(t.length - 1e-3);
            assert!((near.pos - f0.pos).length() < 2e-3, "map {id} not continuous at seam");
            assert!(t.frame(-1.0).pos.distance(t.frame(t.length - 1.0).pos) < 1e-2);
            for i in 0..80 {
                let s = i as f32 / 80.0 * t.length;
                let a = t.center(s);
                let b = t.center(s + 0.5);
                let horiz = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt();
                assert!((horiz - 0.5).abs() < 0.01, "map {id} arc step {horiz} at {s}");
            }
        }
    }

    #[test]
    fn loop_never_self_intersects_and_has_drivable_curvature() {
        for id in 0..MAP_COUNT {
            let t = Track::map(id);
            let mut min_r = f32::INFINITY;
            for i in 0..400 {
                let s = i as f32 / 400.0 * t.length;
                let k = t.frame(s).curvature.abs();
                assert!(k.is_finite());
                min_r = min_r.min(1.0 / k.max(1e-6));
                // radius from origin must stay positive and bounded for a simple star-shaped loop
                let p = t.center(s);
                let r = (p.x * p.x + p.z * p.z).sqrt();
                assert!(r > 200.0 && r < 700.0, "map {id} radius {r} at {s}");
            }
            assert!(min_r > 100.0, "map {id} min curvature radius {min_r}");
        }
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
                let s = i as f32 / 40.0 * t.length;
                let f = t.frame(s);
                assert!(f.bank.abs() <= 0.2201);
            }
        }
        assert_eq!(names.len(), MAP_COUNT);
        assert!(biomes.len() >= 8);
        assert_eq!(Track::map(MAP_COUNT).id, 0);
        assert_eq!(MAP_COUNT, 23);
        for expected in ["Альпы", "Барселона", "Китайская стена", "Токио"] {
            let t = (0..MAP_COUNT).map(Track::map).find(|t| t.name == expected);
            assert!(t.is_some(), "missing track {expected}");
        }
    }
}
