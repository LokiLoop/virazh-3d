//! Procedural 3D track in track-space coordinates.
//!
//! Each map has its own closed control-point layout (centripetal Catmull-Rom
//! spline, lightly smoothed and resampled by arc length), so layouts do not
//! repeat. `s` = distance along the road (metres), `d` = lateral offset
//! (positive = screen-right / driver's right), world forward is +Z.

use crate::theme::Theme;
use glam::Vec3;

pub const ROAD_HALF: f32 = 7.5;
pub const TRACK_LEN: f32 = 2400.0;
pub const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
pub const MAP_COUNT: usize = 28;

const TAU: f32 = std::f32::consts::TAU;
const LUT_N: usize = 2048;
const CR_SEG_SAMPLES: usize = 32;
const SMOOTH_N: usize = 512;
const SMOOTH_PASSES: usize = 128;

#[derive(Clone, Debug)]
pub struct Track {
    pub id: usize,
    pub name: &'static str,
    pub tagline: &'static str,
    pub length: f32,
    pub half_width: f32,
    pub theme: Theme,
    /// Uniform arc-length centreline samples (count = LUT_N).
    px: Vec<f32>,
    pz: Vec<f32>,
    /// Horizontal unit tangents per sample.
    tx: Vec<f32>,
    tz: Vec<f32>,
    /// Signed curvature per sample (1/m, positive = bends toward track-right).
    curv: Vec<f32>,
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
    /// Closed loop control points in layout space (x, z); rescaled to `length`.
    path: &'static [(f32, f32)],
    hill: (f32, f32, f32),
    hill2: (f32, f32, f32),
}

const SPECS: [Spec; MAP_COUNT] = [
    Spec {
        name: "Закатное побережье",
        tagline: "Классический спринт вдоль океана на закате",
        length: 2400.0,
        half: 7.5,
        bank: 26.0,
        hill: (2.4, 1.0 / 95.0, 0.4),
        path: &[(0.00, 1.45), (0.95, 1.35), (1.55, 0.55), (1.45, -0.45), (0.60, -1.15), (-0.45, -1.25), (-1.35, -0.60), (-1.55, 0.35), (-0.90, 1.05)],
        hill2: (0.7, 1.0 / 31.0, 2.1),
    },
    Spec {
        name: "Неоновый каньон",
        tagline: "Ночной мегаполис, мокрый асфальт и неон",
        length: 2300.0,
        half: 7.0,
        bank: 30.0,
        hill: (1.2, 1.0 / 80.0, 1.0),
        path: &[(0.00, 1.30), (1.10, 1.30), (1.20, 0.20), (0.50, -0.30), (1.10, -1.10), (0.00, -1.35), (-0.60, -0.50), (-1.30, -0.70), (-1.40, 0.60), (-0.50, 1.10)],
        hill2: (0.4, 1.0 / 25.0, 0.3),
    },
    Spec {
        name: "Ледяной серпантин",
        tagline: "Крутые виражи среди снежных сосен",
        length: 2600.0,
        half: 7.2,
        bank: 32.0,
        hill: (4.5, 1.0 / 120.0, 0.7),
        path: &[(0.00, 1.50), (1.00, 1.45), (1.60, 0.90), (1.10, 0.30), (0.20, 0.60), (-0.50, 1.00), (-1.10, 0.60), (-0.70, 0.00), (0.10, -0.30), (1.00, -0.50), (1.30, -1.15), (0.30, -1.50), (-0.70, -1.25), (-1.40, -0.60), (-1.50, 0.40), (-0.90, 1.10)],
        hill2: (1.2, 1.0 / 37.0, 0.2),
    },
    Spec {
        name: "Коралловые отмели",
        tagline: "Бирюзовая лагуна, пальмы и тёплый бриз",
        length: 2200.0,
        half: 7.8,
        bank: 24.0,
        hill: (1.8, 1.0 / 110.0, 0.15),
        path: &[(0.00, 1.20), (0.90, 1.25), (1.55, 0.70), (1.45, -0.20), (0.80, -0.55), (0.55, -1.25), (-0.25, -1.35), (-0.80, -0.70), (-1.35, -0.90), (-1.60, -0.10), (-1.20, 0.80), (-0.40, 0.95)],
        hill2: (0.5, 1.0 / 29.0, 1.4),
    },
    Spec {
        name: "Обсидиановые дюны",
        tagline: "Барханы, месы и низкое пустынное солнце",
        length: 2700.0,
        half: 8.0,
        bank: 22.0,
        hill: (5.5, 1.0 / 140.0, 0.3),
        path: &[(0.00, 0.90), (0.90, 0.90), (1.70, 0.75), (2.00, 0.20), (1.80, -0.50), (1.00, -0.85), (0.00, -0.90), (-0.90, -0.85), (-1.45, -1.10), (-1.95, -0.45), (-1.85, 0.40), (-1.20, 0.95), (-0.30, 1.00)],
        hill2: (1.4, 1.0 / 43.0, 1.8),
    },
    Spec {
        name: "Гроза на мысе",
        tagline: "Ливень, молнии и скалистые утёсы",
        length: 2800.0,
        half: 7.3,
        bank: 30.0,
        hill: (3.6, 1.0 / 105.0, 1.2),
        path: &[(0.00, 1.20), (0.80, 1.35), (1.25, 0.85), (0.85, 0.35), (1.50, 0.05), (1.60, -0.70), (1.00, -1.20), (0.15, -1.05), (-0.40, -1.45), (-1.20, -1.10), (-1.10, -0.30), (-1.65, 0.25), (-1.30, 1.00), (-0.50, 1.05)],
        hill2: (1.0, 1.0 / 33.0, 0.6),
    },
    Spec {
        name: "Аметистовые пустоши",
        tagline: "Сияющие кристаллы под северным небом",
        length: 2500.0,
        half: 7.6,
        bank: 28.0,
        hill: (4.8, 1.0 / 112.0, 0.9),
        path: &[(0.10, 1.55), (1.00, 1.15), (1.45, 0.35), (0.95, -0.35), (1.25, -1.05), (0.35, -1.45), (-0.55, -1.15), (-0.75, -0.30), (-1.50, 0.05), (-1.15, 0.95), (-0.45, 1.10)],
        hill2: (1.3, 1.0 / 35.0, 2.7),
    },
    Spec {
        name: "Гавань Цереры",
        tagline: "Краны, контейнеры и рассвет над портом",
        length: 2450.0,
        half: 7.4,
        bank: 27.0,
        hill: (1.0, 1.0 / 90.0, 0.2),
        path: &[(-0.20, 1.30), (0.90, 1.30), (1.55, 1.00), (1.60, 0.10), (1.00, -0.10), (1.00, -1.20), (0.10, -1.35), (-0.50, -0.90), (-1.50, -1.00), (-1.65, -0.20), (-1.20, 0.90), (-0.60, 1.25)],
        hill2: (0.35, 1.0 / 28.0, 1.5),
    },
    Spec {
        name: "Кремниевые сопки",
        tagline: "Зелёные холмы, турбины и солнечные панели",
        length: 2650.0,
        half: 7.6,
        bank: 26.0,
        hill: (6.0, 1.0 / 130.0, 0.5),
        path: &[(0.00, 1.30), (1.00, 1.10), (1.60, 0.40), (1.40, -0.40), (0.70, -0.90), (0.55, -0.25), (-0.15, 0.05), (-0.55, -0.75), (-1.30, -0.95), (-1.60, -0.20), (-1.25, 0.80), (-0.50, 1.20)],
        hill2: (1.6, 1.0 / 41.0, 2.2),
    },
    Spec {
        name: "Изумрудный разлом",
        tagline: "Туманный лес, плотные сосны и мшистые скалы",
        length: 2550.0,
        half: 7.0,
        bank: 30.0,
        hill: (3.8, 1.0 / 100.0, 1.4),
        path: &[(0.00, 1.45), (0.85, 1.40), (1.40, 0.90), (1.15, 0.20), (0.45, 0.00), (0.65, -0.55), (1.35, -0.75), (1.25, -1.30), (0.40, -1.45), (-0.40, -1.10), (-0.45, -0.35), (-1.20, -0.25), (-1.60, 0.40), (-1.20, 1.10), (-0.50, 1.30)],
        hill2: (1.1, 1.0 / 32.0, 0.1),
    },
    Spec {
        name: "Полярный шторм",
        tagline: "Полярная ночь, сияние и длинные дуги",
        length: 2900.0,
        half: 7.8,
        bank: 28.0,
        hill: (5.2, 1.0 / 150.0, 1.1),
        path: &[(0.00, 0.90), (1.00, 0.85), (1.90, 0.55), (2.15, -0.10), (1.75, -0.75), (0.90, -0.85), (0.35, -1.25), (-0.55, -1.35), (-1.30, -0.90), (-1.95, -1.00), (-2.15, -0.30), (-1.90, 0.45), (-1.10, 0.85), (-0.50, 1.20)],
        hill2: (1.5, 1.0 / 45.0, 2.9),
    },
    Spec {
        name: "Альпы",
        tagline: "Серпантин среди снежных вершин и солнечных долин",
        length: 2580.0,
        half: 7.1,
        bank: 33.0,
        hill: (6.0, 1.0 / 135.0, 0.7),
        path: &[(0.00, 1.50), (0.90, 1.50), (1.60, 1.00), (1.50, 0.30), (0.90, 0.15), (0.55, 0.65), (-0.05, 0.45), (-0.35, -0.20), (0.35, -0.60), (1.20, -0.55), (1.65, -1.15), (0.90, -1.55), (0.00, -1.30), (-0.65, -0.65), (-1.35, -0.85), (-1.60, -0.20), (-1.20, 0.60), (-1.60, 1.05), (-0.80, 1.30)],
        hill2: (1.5, 1.0 / 40.0, 0.4),
    },
    Spec {
        name: "Барселона",
        tagline: "Городские бульвары, мозаика Гауди и тёплое море",
        length: 2350.0,
        half: 7.4,
        bank: 28.0,
        hill: (1.4, 1.0 / 85.0, 0.9),
        path: &[(0.00, 1.10), (1.00, 1.20), (1.50, 0.70), (1.10, 0.20), (1.60, -0.30), (1.35, -1.05), (0.50, -1.25), (-0.20, -0.80), (-0.90, -1.20), (-1.50, -0.75), (-1.35, 0.00), (-1.65, 0.60), (-1.10, 1.15), (-0.40, 1.05)],
        hill2: (0.5, 1.0 / 29.0, 1.7),
    },
    Spec {
        name: "Китайская стена",
        tagline: "Древние стены, изумрудные горы и крутые подъёмы",
        length: 2750.0,
        half: 7.2,
        bank: 34.0,
        hill: (5.8, 1.0 / 128.0, 1.2),
        path: &[(0.00, 1.35), (0.75, 1.55), (1.45, 1.20), (1.15, 0.60), (1.65, 0.15), (1.45, -0.65), (0.75, -0.95), (0.55, -0.35), (-0.10, -0.45), (-0.35, -1.20), (-1.20, -1.35), (-1.65, -0.70), (-1.25, -0.10), (-1.60, 0.55), (-1.10, 1.25), (-0.45, 1.20)],
        hill2: (1.4, 1.0 / 38.0, 2.4),
    },
    Spec {
        name: "Дубай",
        tagline: "Небоскрёбы, барханы и ночные огни Залива",
        length: 2720.0,
        half: 7.8,
        bank: 25.0,
        hill: (4.0, 1.0 / 125.0, 0.2),
        path: &[(0.00, 0.85), (1.00, 0.90), (1.90, 0.65), (2.10, 0.00), (1.70, -0.60), (1.20, -0.40), (0.80, -1.05), (0.00, -1.35), (-0.80, -1.00), (-1.50, -1.20), (-2.00, -0.60), (-1.90, 0.25), (-1.20, 0.90), (-0.40, 0.95)],
        hill2: (1.1, 1.0 / 36.0, 1.1),
    },
    Spec {
        name: "Французская Гвиана",
        tagline: "Тропические джунгли, ливень и старые форты",
        length: 2420.0,
        half: 7.0,
        bank: 31.0,
        hill: (3.2, 1.0 / 100.0, 1.8),
        path: &[(0.00, 1.30), (0.90, 1.45), (1.55, 1.00), (1.30, 0.35), (0.55, 0.45), (0.15, -0.15), (0.90, -0.35), (1.55, -0.70), (1.25, -1.35), (0.35, -1.45), (-0.40, -1.00), (-1.10, -1.35), (-1.65, -0.80), (-1.35, -0.10), (-1.60, 0.55), (-1.00, 1.10), (-0.40, 1.05)],
        hill2: (0.9, 1.0 / 32.0, 0.5),
    },
    Spec {
        name: "Исландия",
        tagline: "Ледники, гейзеры и полярное сияние над лавой",
        length: 2960.0,
        half: 7.6,
        bank: 27.0,
        hill: (5.0, 1.0 / 146.0, 1.6),
        path: &[(0.00, 1.00), (1.10, 1.00), (2.00, 0.75), (2.20, 0.05), (1.85, -0.55), (1.00, -0.55), (0.45, -1.00), (0.60, -1.55), (-0.25, -1.60), (-0.60, -0.95), (-1.30, -1.10), (-2.00, -0.75), (-2.15, -0.05), (-1.60, 0.75), (-0.80, 1.05), (-0.35, 0.95)],
        hill2: (1.6, 1.0 / 43.0, 0.8),
    },
    Spec {
        name: "Лондон",
        tagline: "Мокрый асфальт, туман и огни Сити",
        length: 2260.0,
        half: 7.3,
        bank: 29.0,
        hill: (1.1, 1.0 / 80.0, 1.3),
        path: &[(0.00, 1.00), (0.90, 1.15), (1.45, 0.75), (1.10, 0.25), (1.55, -0.20), (1.30, -0.90), (0.55, -1.15), (-0.05, -0.75), (-0.75, -1.15), (-1.40, -0.85), (-1.30, -0.15), (-1.60, 0.45), (-1.10, 1.00), (-0.45, 0.85)],
        hill2: (0.4, 1.0 / 27.0, 2.2),
    },
    Spec {
        name: "Монако",
        tagline: "Княжество у моря: шиканы, тоннель и яхты",
        length: 2160.0,
        half: 7.0,
        bank: 32.0,
        hill: (1.6, 1.0 / 90.0, 0.6),
        path: &[(0.00, 0.90), (0.85, 1.05), (1.35, 0.55), (1.05, 0.05), (1.55, -0.25), (1.45, -0.95), (0.75, -1.20), (0.25, -0.75), (0.55, -0.15), (-0.10, -0.10), (-0.55, -0.85), (-1.25, -1.05), (-1.55, -0.40), (-1.15, 0.20), (-1.55, 0.75), (-0.85, 1.15), (-0.35, 0.85)],
        hill2: (0.55, 1.0 / 30.0, 1.9),
    },
    Spec {
        name: "Невада",
        tagline: "Солёные равнины, кактусы и закат над пустыней",
        length: 2680.0,
        half: 7.9,
        bank: 23.0,
        hill: (4.6, 1.0 / 120.0, 2.0),
        path: &[(0.00, 0.85), (1.00, 0.85), (2.00, 0.70), (2.25, 0.10), (1.90, -0.60), (1.10, -0.75), (0.60, -1.15), (-0.20, -1.25), (-1.00, -0.85), (-1.75, -1.05), (-2.15, -0.45), (-2.00, 0.35), (-1.25, 0.85), (-0.50, 0.95)],
        hill2: (1.3, 1.0 / 39.0, 0.9),
    },
    Spec {
        name: "Порт Сан-Диего",
        tagline: "Тихоокеанский порт, мосты и закатный бриз",
        length: 2520.0,
        half: 7.5,
        bank: 27.0,
        hill: (1.8, 1.0 / 95.0, 1.1),
        path: &[(0.00, 1.15), (0.95, 1.20), (1.60, 0.75), (1.35, 0.15), (0.75, -0.05), (0.95, -0.75), (1.45, -1.15), (0.65, -1.40), (-0.10, -1.00), (-0.80, -1.30), (-1.50, -0.90), (-1.35, -0.15), (-1.65, 0.50), (-1.00, 1.15), (-0.40, 1.05)],
        hill2: (0.6, 1.0 / 31.0, 0.3),
    },
    Spec {
        name: "Венеция",
        tagline: "Каналы, мосты и гондолы в лучах заката",
        length: 2480.0,
        half: 7.2,
        bank: 30.0,
        hill: (2.2, 1.0 / 98.0, 1.5),
        path: &[(0.00, 1.10), (0.90, 1.25), (1.50, 0.80), (1.20, 0.25), (0.50, 0.35), (0.10, -0.20), (0.85, -0.45), (1.50, -0.85), (1.05, -1.40), (0.15, -1.35), (-0.45, -0.85), (-1.15, -1.20), (-1.60, -0.55), (-1.25, 0.15), (-1.60, 0.75), (-0.90, 1.20), (-0.40, 1.00)],
        hill2: (0.7, 1.0 / 33.0, 2.6),
    },
    Spec {
        name: "Токио",
        tagline: "Неоновые улицы, скоростное шоссе и ночной мегаполис",
        length: 2840.0,
        half: 7.7,
        bank: 28.0,
        hill: (3.4, 1.0 / 110.0, 0.4),
        path: &[(0.00, 1.10), (1.10, 1.10), (2.00, 0.90), (2.25, 0.20), (1.95, -0.50), (1.20, -0.70), (0.55, -0.35), (0.05, -0.85), (0.50, -1.45), (-0.30, -1.60), (-1.10, -1.20), (-1.80, -1.35), (-2.10, -0.60), (-1.85, 0.30), (-1.20, 0.95), (-0.45, 0.95)],
        hill2: (1.0, 1.0 / 35.0, 1.4),
    },
        // Монца (Autodromo Nazionale Monza); OSM relation 284565; (c) OpenStreetMap contributors, ODbL 1.0.
        Spec {
            name: "Монца",
            tagline: "Парк скорости: длинные прямые, шиканы и параболика",
            length: 2950.0,
            half: 7.6,
            bank: 26.0,
            hill: (1.6, 1.0 / 110.0, 0.4),
            path: &[
                (0.00, 278.27), (72.02, 278.27), (144.04, 279.42), (214.60, 280.53),
                (286.62, 281.66), (339.97, 262.32), (408.47, 284.03), (478.93, 286.83),
                (549.17, 274.17), (606.03, 231.04), (641.70, 168.95), (658.08, 100.43),
                (671.14, 29.59), (682.67, -41.51), (716.77, -95.65), (744.56, -160.46),
                (772.74, -226.65), (729.15, -272.82), (658.50, -286.83), (596.22, -277.11),
                (554.81, -218.16), (513.41, -159.22), (467.27, -104.09), (414.42, -55.15),
                (362.71, -7.14), (309.92, 41.87), (257.13, 90.87), (193.15, 106.21),
                (132.16, 136.60), (60.14, 137.99), (-11.89, 138.60), (-83.92, 138.61),
                (-154.48, 138.61), (-226.51, 138.55), (-298.54, 138.48), (-370.50, 139.35),
                (-400.02, 195.09), (-355.23, 248.83), (-286.07, 267.02), (-214.55, 275.50),
                (-144.06, 277.94), (-72.03, 278.11),
            ],
            hill2: (0.45, 1.0 / 34.0, 1.3),
        },
        // Спа-Франкоршам (Circuit de Spa-Francorchamps); OSM relation 284560; (c) OpenStreetMap contributors, ODbL 1.0.
        Spec {
            name: "Спа-Франкоршам",
            tagline: "Арденнский лес, Eau Rouge и мокрый асфальт",
            length: 2980.0,
            half: 7.6,
            bank: 28.0,
            hill: (6.0, 1.0 / 130.0, 0.8),
            path: &[
                (0.00, -194.30), (74.56, -194.30), (113.74, -212.57), (51.33, -253.26),
                (-16.56, -279.37), (-89.73, -293.65), (-160.89, -308.98), (-231.35, -319.28),
                (-302.70, -311.85), (-377.12, -316.26), (-448.89, -305.99), (-521.33, -288.37),
                (-593.78, -270.74), (-664.67, -253.40), (-737.10, -235.75), (-780.82, -189.81),
                (-847.16, -159.80), (-857.64, -88.25), (-864.41, -13.99), (-819.09, -4.51),
                (-811.53, -77.94), (-742.52, -97.77), (-671.28, -119.44), (-600.99, -144.27),
                (-540.88, -116.04), (-527.95, -45.97), (-570.35, 13.08), (-616.57, 71.58),
                (-622.38, 134.88), (-594.11, 192.73), (-628.20, 257.24), (-600.81, 310.33),
                (-532.20, 319.28), (-486.24, 261.44), (-462.58, 190.96), (-458.11, 118.49),
                (-459.14, 43.99), (-432.34, -22.93), (-387.37, -82.35), (-319.23, -104.13),
                (-245.76, -116.62), (-178.28, -144.08), (-144.76, -189.39), (-74.56, -194.45),
            ],
            hill2: (1.30, 1.0 / 40.0, 2.1),
        },
        // Интерлагос (Autódromo José Carlos Pace (Interlagos)); OSM relation 6781071; (c) OpenStreetMap contributors, ODbL 1.0.
        Spec {
            name: "Интерлагос",
            tagline: "Волны Сан-Паулу: спуск, подъём и S do Senna",
            length: 2850.0,
            half: 7.2,
            bank: 26.0,
            hill: (4.6, 1.0 / 118.0, 1.7),
            path: &[
                (0.00, 233.49), (61.76, 233.49), (122.08, 233.49), (183.68, 229.82),
                (242.50, 211.79), (295.84, 183.63), (350.45, 154.78), (404.00, 124.12),
                (439.20, 76.15), (453.30, 16.14), (453.93, -45.39), (433.29, -100.54),
                (391.39, -142.90), (345.55, -103.05), (304.16, -59.16), (281.16, -3.97),
                (309.59, 48.76), (362.45, 77.70), (357.13, 116.25), (296.28, 110.38),
                (243.84, 80.64), (198.64, 104.70), (232.32, 153.56), (190.66, 183.21),
                (129.08, 186.85), (84.17, 148.48), (83.98, 90.92), (122.76, 42.89),
                (162.08, -4.73), (200.69, -51.08), (237.28, -100.67), (243.22, -160.54),
                (219.05, -215.77), (169.26, -233.57), (115.84, -202.58), (63.43, -172.71),
                (9.63, -142.38), (-45.08, -113.85), (-97.88, -84.74), (-151.24, -53.65),
                (-203.21, -20.45), (-236.97, 28.43), (-236.12, 89.02), (-199.86, 137.93),
                (-214.04, 191.02), (-183.72, 231.78), (-122.08, 233.57), (-61.76, 233.52),
            ],
            hill2: (1.10, 1.0 / 36.0, 0.6),
        },
        // Ред Булл Ринг (Red Bull Ring); OSM relation 5309181; (c) OpenStreetMap contributors, ODbL 1.0.
        Spec {
            name: "Ред Булл Ринг",
            tagline: "Альпийские луга, быстрые дуги и крутые подъёмы",
            length: 2880.0,
            half: 7.2,
            bank: 28.0,
            hill: (5.4, 1.0 / 126.0, 2.2),
            path: &[
                (0.00, 302.01), (61.99, 302.01), (122.54, 302.01), (184.54, 302.01),
                (234.17, 282.99), (253.27, 225.61), (275.02, 167.56), (296.25, 109.32),
                (310.88, 50.60), (322.46, -10.30), (333.10, -71.37), (348.44, -129.78),
                (374.26, -185.96), (404.46, -240.10), (434.33, -292.76), (385.73, -302.01),
                (325.29, -288.37), (268.10, -268.62), (212.09, -242.06), (156.30, -215.04),
                (101.71, -188.84), (44.26, -165.64), (-14.73, -146.57), (-72.29, -127.88),
                (-56.86, -79.69), (-0.99, -54.32), (59.07, -55.11), (116.24, -78.78),
                (172.86, -104.04), (230.20, -101.71), (254.45, -48.61), (239.82, 11.61),
                (220.59, 68.72), (166.32, 90.47), (113.47, 59.43), (54.69, 46.61),
                (-6.00, 58.04), (-66.06, 73.39), (-124.79, 88.09), (-185.03, 102.73),
                (-245.25, 117.48), (-293.63, 148.88), (-298.70, 210.24), (-299.27, 272.18),
                (-246.23, 295.42), (-184.51, 300.82), (-122.54, 302.00), (-61.99, 302.00),
            ],
            hill2: (1.20, 1.0 / 38.0, 1.0),
        },
        // Зандвоорт (Circuit Zandvoort); OSM relation 13545573; (c) OpenStreetMap contributors, ODbL 1.0.
        Spec {
            name: "Зандвоорт",
            tagline: "Дюны Северного моря, банковые виражи и ветер",
            length: 2920.0,
            half: 7.0,
            bank: 32.0,
            hill: (3.4, 1.0 / 108.0, 0.9),
            path: &[
                (0.00, 285.56), (65.89, 285.56), (130.32, 285.56), (195.69, 282.37),
                (193.81, 230.72), (128.38, 227.72), (64.44, 222.75), (2.09, 205.01),
                (-45.71, 246.99), (-87.62, 224.30), (-48.20, 173.75), (-13.25, 118.22),
                (2.59, 55.96), (20.87, -6.83), (66.88, -51.18), (114.24, -96.17),
                (138.09, -155.89), (154.48, -219.34), (125.84, -274.55), (63.12, -285.68),
                (0.15, -272.05), (-65.54, -267.22), (-105.88, -225.51), (-109.73, -160.27),
                (-75.80, -113.00), (-30.80, -156.43), (10.88, -207.02), (63.15, -190.01),
                (50.27, -126.34), (25.26, -67.02), (-8.00, -10.18), (-46.98, 41.06),
                (-92.38, 88.80), (-132.19, 134.16), (-139.51, 185.34), (-196.00, 156.92),
                (-251.89, 122.03), (-306.78, 88.32), (-359.31, 113.88), (-383.06, 173.65),
                (-373.29, 237.51), (-325.69, 279.07), (-260.65, 285.68), (-196.22, 285.54),
                (-130.32, 285.56), (-65.89, 285.56),
            ],
            hill2: (0.90, 1.0 / 33.0, 2.4),
        },
];

type P2 = (f32, f32);

fn mix2(a: P2, b: P2, t: f32) -> P2 {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn dist2(a: P2, b: P2) -> f32 {
    ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
}

/// One sample of a closed centripetal Catmull-Rom spline segment p1..p2.
fn cr_point(p0: P2, p1: P2, p2: P2, p3: P2, t: f32) -> P2 {
    let knot = |a: P2, b: P2| dist2(a, b).max(1e-4).sqrt();
    let t0 = 0.0f32;
    let t1 = t0 + knot(p0, p1);
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let tt = t1 + (t2 - t1) * t;
    let a1 = mix2(p0, p1, (tt - t0) / (t1 - t0));
    let a2 = mix2(p1, p2, (tt - t1) / (t2 - t1));
    let a3 = mix2(p2, p3, (tt - t2) / (t3 - t2));
    let b1 = mix2(a1, a2, (tt - t0) / (t2 - t0));
    let b2 = mix2(a2, a3, (tt - t1) / (t3 - t1));
    mix2(b1, b2, (tt - t1) / (t2 - t1))
}

fn cum_len(pts: &[P2]) -> (Vec<f32>, f32) {
    let n = pts.len();
    let mut cum = Vec::with_capacity(n + 1);
    cum.push(0.0);
    let mut acc = 0.0;
    for i in 0..n {
        acc += dist2(pts[i], pts[(i + 1) % n]);
        cum.push(acc);
    }
    (cum, acc)
}

fn resample_closed(src: &[P2], cum: &[f32], total: f32, count: usize) -> Vec<P2> {
    let n = src.len();
    let mut out = Vec::with_capacity(count);
    let mut j = 0usize;
    for k in 0..count {
        let target = k as f32 / count as f32 * total;
        while j + 1 < n && cum[j + 1] < target {
            j += 1;
        }
        let s0 = cum[j];
        let s1 = cum[j + 1];
        let t = if s1 > s0 { (target - s0) / (s1 - s0) } else { 0.0 };
        out.push(mix2(src[j], src[(j + 1) % n], t.clamp(0.0, 1.0)));
    }
    out
}

/// Deterministic name palette for community seed tracks (pick by seed hash).
const SEED_NAMES: [&str; 10] = [
    "НЕОНОВЫЙ ХРЕБЕТ",
    "ГОРОДСКАЯ ДУГА",
    "ЗАКАТНЫЙ СЕРПАНТИН",
    "ГРОЗОВОЙ ТРАКТ",
    "ХРУСТАЛЬНЫЙ ПОВОРОТ",
    "ПЕПЕЛЬНАЯ ПЕТЛЯ",
    "ВОЛНОВОЙ КАНЬОН",
    "ПОЛЯРНЫЙ ВИТОК",
    "БАГРОВЫЙ ПЕРЕВАЛ",
    "ЛАЗУРНАЯ ПЕТЛЯ",
];
const SEED_TAGLINES: [&str; 4] = [
    "Сгенерирована по сиду сообщества",
    "16 секторов: повороты, спуски и подъёмы",
    "Уникальная петля — сид задаёт каждую дугу",
    "Трасса сообщества, собранная из 16 секторов",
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
        let (px, pz, tx, tz, curv) = build_path(s.path, length);
        let t = Self {
            id,
            name: s.name,
            tagline: s.tagline,
            length,
            half_width: s.half,
            theme: Theme::preset(id),
            px,
            pz,
            tx,
            tz,
            curv,
            hill: periodic(s.hill),
            hill2: periodic(s.hill2),
            bank: s.bank,
        };
        t
    }

    /// Default sunset-coast circuit.
    pub fn coast() -> Self {
        Self::map(0)
    }

    /// Deterministic community track generated from a 32-bit seed (UGC seed tracks).
    pub fn from_seed(seed: u32) -> Self {
        let mut state = seed.wrapping_mul(0x9E37_79B1) ^ 0xA5A5_5A5A;
        if state == 0 {
            state = 0x1234_5678;
        }
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as f32 / u32::MAX as f32
        };
        let n = 16usize;
        let k2 = 0.26 + next() * 0.22;
        let k3 = 0.20 + next() * 0.20;
        let k4 = 0.08 + next() * 0.14;
        let (p2, p3, p4, rot) = (next() * TAU, next() * TAU, next() * TAU, next() * TAU);
        let mut ctrl: Vec<P2> = Vec::with_capacity(n);
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + rot;
            let jitter = 1.0 + (next() - 0.5) * 0.08;
            let r = (1.35 + k2 * (2.0 * a + p2).sin() + k3 * (3.0 * a + p3).sin() + k4 * (4.0 * a + p4).sin()) * jitter;
            ctrl.push((a.cos() * r.max(0.55), a.sin() * r.max(0.55)));
        }
        let length = 2250.0 + next() * 600.0;
        let half_width = 7.0 + next() * 0.9;
        let bank = 24.0 + next() * 9.0;
        let (px, pz, tx, tz, curv) = build_path(&ctrl, length);
        let periodic = |(a, f, p): (f32, f32, f32)| {
            let k = (f * length / TAU).round().max(1.0);
            (a, k * TAU / length, p)
        };
        let hill = periodic((1.5 + next() * 3.8, 1.0 / (80.0 + next() * 60.0), next() * TAU));
        let hill2 = periodic((0.35 + next() * 1.1, 1.0 / (26.0 + next() * 20.0), next() * TAU));
        let nh = seed.wrapping_mul(0x9E37_79B1) ^ 0x5F35_6A2C;
        Self {
            id: seed as usize,
            name: SEED_NAMES[(nh >> 7) as usize % SEED_NAMES.len()],
            tagline: SEED_TAGLINES[(nh >> 19) as usize % SEED_TAGLINES.len()],
            length,
            half_width,
            theme: Theme::preset(seed as usize % MAP_COUNT),
            px,
            pz,
            tx,
            tz,
            curv,
            hill,
            hill2,
            bank,
        }
    }

    fn at(&self, s: f32) -> (usize, usize, f32, f32) {
        let s = s.rem_euclid(self.length);
        let f = s / self.length * LUT_N as f32;
        let i0 = (f.floor() as usize) % LUT_N;
        let i1 = (i0 + 1) % LUT_N;
        let t = f - f.floor();
        (i0, i1, t, s)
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

    /// Water plane height: always at least 3 m below the lowest road point so the
    /// road never dips into the sea and embankments meet the water below the track.
    pub fn sea_level(&self) -> f32 {
        let mut min = f32::MAX;
        for i in 0..512 {
            let s = i as f32 / 512.0 * self.length;
            min = min.min(self.elev(s));
        }
        min - 3.0
    }

    /// World position of the centreline.
    pub fn center(&self, s: f32) -> Vec3 {
        let (i0, i1, t, s) = self.at(s);
        let x = self.px[i0] + (self.px[i1] - self.px[i0]) * t;
        let z = self.pz[i0] + (self.pz[i1] - self.pz[i0]) * t;
        Vec3::new(x, self.elev(s), z)
    }

    pub fn frame(&self, s: f32) -> Frame {
        let (i0, i1, t, s) = self.at(s);
        let x = self.px[i0] + (self.px[i1] - self.px[i0]) * t;
        let z = self.pz[i0] + (self.pz[i1] - self.pz[i0]) * t;
        let htx = self.tx[i0] + (self.tx[i1] - self.tx[i0]) * t;
        let htz = self.tz[i0] + (self.tz[i1] - self.tz[i0]) * t;
        let hn = (htx * htx + htz * htz).sqrt().max(1e-6);
        let (nx, nz) = (htx / hn, htz / hn);
        let dy = self.elev_d(s);
        let tangent = Vec3::new(nx, dy, nz).normalize();
        let right0 = tangent.cross(WORLD_UP).normalize();
        let up0 = right0.cross(tangent).normalize();
        let curvature = self.curv[i0] + (self.curv[i1] - self.curv[i0]) * t;
        let bank = (curvature * self.bank).clamp(-0.22, 0.22);
        let (sb, cb) = bank.sin_cos();
        let right = right0 * cb - up0 * sb;
        let up = right0 * sb + up0 * cb;
        Frame {
            pos: Vec3::new(x, self.elev(s), z),
            tangent,
            right,
            up,
            bank,
            curvature,
        }
    }

    /// Road-surface point at (s, d).
    pub fn point(&self, s: f32, d: f32) -> Vec3 {
        let f = self.frame(s);
        f.pos + f.right * d
    }
}

/// Builds the uniform arc-length centreline LUT from a closed control polygon.
fn build_path(ctrl: &[P2], length: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    let n = ctrl.len();
    // 1. centripetal Catmull-Rom through the control points
    let mut raw: Vec<P2> = Vec::with_capacity(n * CR_SEG_SAMPLES);
    for i in 0..n {
        let p0 = ctrl[(i + n - 1) % n];
        let p1 = ctrl[i];
        let p2 = ctrl[(i + 1) % n];
        let p3 = ctrl[(i + 2) % n];
        for k in 0..CR_SEG_SAMPLES {
            raw.push(cr_point(p0, p1, p2, p3, k as f32 / CR_SEG_SAMPLES as f32));
        }
    }
    // 2. uniform resample + light Gaussian-like smoothing for drivable corners
    let (rcum, rtotal) = cum_len(&raw);
    let mut pts = resample_closed(&raw, &rcum, rtotal, SMOOTH_N);
    let mut tmp = pts.clone();
    for _ in 0..SMOOTH_PASSES {
        for i in 0..SMOOTH_N {
            let a = pts[(i + SMOOTH_N - 1) % SMOOTH_N];
            let b = pts[i];
            let c = pts[(i + 1) % SMOOTH_N];
            tmp[i] = ((a.0 + 2.0 * b.0 + c.0) * 0.25, (a.1 + 2.0 * b.1 + c.1) * 0.25);
        }
        std::mem::swap(&mut pts, &mut tmp);
    }
    // 3. scale the loop so its perimeter matches the spec length, then sample LUT_N
    //    with a C1 Catmull-Rom pass: linear interpolation of the coarse smoothed
    //    polygon leaves 4-5 m kinks that make the road edges zigzag.
    let (scum, stotal) = cum_len(&pts);
    let scale = length / stotal.max(1e-3);
    let mut lut = Vec::with_capacity(LUT_N);
    let mut j = 0usize;
    for k in 0..LUT_N {
        let target = k as f32 / LUT_N as f32 * stotal;
        while j + 1 < SMOOTH_N && scum[j + 1] < target {
            j += 1;
        }
        let s0 = scum[j];
        let s1 = scum[j + 1];
        let t = if s1 > s0 { ((target - s0) / (s1 - s0)).clamp(0.0, 1.0) } else { 0.0 };
        let n = SMOOTH_N;
        let p = cr_point(pts[(j + n - 1) % n], pts[j], pts[(j + 1) % n], pts[(j + 2) % n], t);
        lut.push((p.0 * scale, p.1 * scale));
    }
    let mut px = Vec::with_capacity(LUT_N);
    let mut pz = Vec::with_capacity(LUT_N);
    for p in &lut {
        px.push(p.0);
        pz.push(p.1);
    }
    // 4. horizontal tangents and signed curvature per sample
    let mut tx = vec![0.0f32; LUT_N];
    let mut tz = vec![0.0f32; LUT_N];
    for i in 0..LUT_N {
        let a = (i + LUT_N - 1) % LUT_N;
        let b = (i + 1) % LUT_N;
        let dx = px[b] - px[a];
        let dz = pz[b] - pz[a];
        let l = (dx * dx + dz * dz).sqrt().max(1e-6);
        tx[i] = dx / l;
        tz[i] = dz / l;
    }
    let ds = length / LUT_N as f32;
    let mut curv = vec![0.0f32; LUT_N];
    for i in 0..LUT_N {
        let a = (i + LUT_N - 1) % LUT_N;
        let b = (i + 1) % LUT_N;
        let dtx = tx[b] - tx[a];
        let dtz = tz[b] - tz[a];
        curv[i] = (dtx * -tz[i] + dtz * tx[i]) / (2.0 * ds);
    }
    (px, pz, tx, tz, curv)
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
    fn loop_is_simple_and_has_drivable_curvature() {
        for id in 0..MAP_COUNT {
            let t = Track::map(id);
            let mut min_r = f32::INFINITY;
            for i in 0..400 {
                let s = i as f32 / 400.0 * t.length;
                let k = t.frame(s).curvature.abs();
                assert!(k.is_finite());
                min_r = min_r.min(1.0 / k.max(1e-6));
            }
            assert!(min_r > 11.0, "map {id} min curvature radius {min_r}");
            // separate passes of the loop (arc distance >= 400 m) never cross
            let n = 256usize;
            let pts: Vec<Vec3> = (0..n).map(|i| t.center(i as f32 / n as f32 * t.length)).collect();
            let arc = t.length / n as f32;
            let mut min_sep = f32::INFINITY;
            for i in 0..n {
                for j in (i + 1)..n {
                    let mut da = (j - i) as f32 * arc;
                    da = da.min(t.length - da);
                    if da < 400.0 {
                        continue;
                    }
                    let d = ((pts[i].x - pts[j].x).powi(2) + (pts[i].z - pts[j].z).powi(2)).sqrt();
                    min_sep = min_sep.min(d);
                }
            }
            assert!(min_sep > 30.0, "map {id} non-local clearance {min_sep}");
        }
    }

    #[test]
    fn maps_have_distinct_shapes() {
        let n = 64usize;
        let shapes: Vec<Vec<(f32, f32)>> = (0..MAP_COUNT)
            .map(|id| {
                let t = Track::map(id);
                let mut pts: Vec<(f32, f32)> = (0..n)
                    .map(|i| {
                        let p = t.center(i as f32 / n as f32 * t.length);
                        (p.x, p.z)
                    })
                    .collect();
                let cx = pts.iter().map(|p| p.0).sum::<f32>() / n as f32;
                let cz = pts.iter().map(|p| p.1).sum::<f32>() / n as f32;
                for p in &mut pts {
                    p.0 -= cx;
                    p.1 -= cz;
                }
                pts
            })
            .collect();
        for a in 0..MAP_COUNT {
            for b in (a + 1)..MAP_COUNT {
                let mut best = f32::INFINITY;
                for rev in [false, true] {
                    for shift in (0..n).step_by(2) {
                        let mut acc = 0.0f32;
                        for i in 0..n {
                            let j = if rev { (n - i + shift) % n } else { (i + shift) % n };
                            let dx = shapes[a][i].0 - shapes[b][j].0;
                            let dz = shapes[a][i].1 - shapes[b][j].1;
                            acc += dx * dx + dz * dz;
                        }
                        best = best.min((acc / n as f32).sqrt());
                    }
                }
                assert!(best > 12.0, "maps {a} and {b} look alike (rms {best} m)");
            }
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
            for i in 0..40 {
                let s = i as f32 / 40.0 * t.length;
                let f = t.frame(s);
                assert!(f.bank.abs() <= 0.2201);
            }
        }
        assert_eq!(names.len(), MAP_COUNT);
        assert_eq!(biomes.len(), MAP_COUNT, "every map must have its own biome");
        assert_eq!(Track::map(MAP_COUNT).id, 0);
        assert_eq!(MAP_COUNT, 28);
        for expected in ["Альпы", "Барселона", "Китайская стена", "Токио", "Монца", "Спа-Франкоршам", "Интерлагос", "Ред Булл Ринг", "Зандвоорт"] {
            let t = (0..MAP_COUNT).map(Track::map).find(|t| t.name == expected);
            assert!(t.is_some(), "missing track {expected}");
        }
    }

    #[test]
    fn seed_tracks_are_deterministic_and_drivable() {
        let mut shapes: Vec<Vec<(f32, f32)>> = Vec::new();
        for seed in [1u32, 7, 42, 2026, 77777, 0xDEAD_BEEF] {
            let a = Track::from_seed(seed);
            let b = Track::from_seed(seed);
            assert_eq!(a.length, b.length);
            assert_eq!(a.px[10], b.px[10]);
            assert_eq!(a.name, b.name);
            assert!(!a.name.is_empty() && !a.tagline.is_empty());
            assert!(a.length >= 2200.0 && a.length <= 2900.0);
            let f0 = a.frame(0.0);
            let fl = a.frame(a.length);
            assert!((f0.pos - fl.pos).length() < 1e-2, "seed {seed} seam");
            let mut min_r = f32::INFINITY;
            for i in 0..300 {
                let s = i as f32 / 300.0 * a.length;
                let f = a.frame(s);
                assert!((f.tangent.length() - 1.0).abs() < 1e-3);
                assert!(f.bank.abs() <= 0.2201);
                min_r = min_r.min(1.0 / f.curvature.abs().max(1e-6));
            }
            assert!(min_r > 11.0, "seed {seed} radius {min_r}");
            let mut pts = Vec::new();
            for i in 0..40 {
                let p = a.center(i as f32 / 40.0 * a.length);
                pts.push((p.x, p.z));
            }
            shapes.push(pts);
        }
        // Distinct seeds should not collapse to the same layout.
        let mut distinct = 0;
        for i in 1..shapes.len() {
            let rms = (shapes[i].iter().zip(&shapes[0]).map(|(a, b)| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sum::<f32>() / shapes[0].len() as f32).sqrt();
            if rms > 8.0 {
                distinct += 1;
            }
        }
        assert!(distinct >= shapes.len() - 2, "seed tracks too similar ({distinct})");
    }

    #[test]
    fn sea_stays_below_every_road_point() {
        for id in 0..MAP_COUNT {
            let t = Track::map(id);
            let sea = t.sea_level();
            for i in 0..512 {
                let p = t.center(i as f32 / 512.0 * t.length);
                assert!(p.y >= sea + 3.0 - 1e-3, "map {id} road dips to {:.2}, sea {:.2}", p.y, sea);
            }
        }
    }
}
