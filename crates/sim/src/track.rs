//! Procedural 3D track in track-space coordinates.
//!
//! `s` = distance along the road parameter (metres), `d` = lateral offset
//! (positive = screen-right / driver's right), world forward is +Z.

use glam::Vec3;

pub const ROAD_HALF: f32 = 7.5;
pub const TRACK_LEN: f32 = 2400.0;
pub const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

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
    pub length: f32,
    pub half_width: f32,
    pub ramps: Vec<Ramp>,
    waves: [(f32, f32, f32); 3], // lat: amp, freq, phase
    hill: (f32, f32, f32),       // elev: amp, freq, phase
    hill2: (f32, f32, f32),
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

impl Track {
    /// Authored sunset-coast circuit used by the sprint slice.
    pub fn coast() -> Self {
        Self {
            length: TRACK_LEN,
            half_width: ROAD_HALF,
            ramps: vec![
                Ramp { s0: 520.0, len: 15.0, height: 1.7 },
                Ramp { s0: 1180.0, len: 16.0, height: 1.9 },
                Ramp { s0: 1860.0, len: 15.0, height: 1.7 },
            ],
            waves: [
                (15.0, 1.0 / 115.0, 0.35),
                (4.6, 1.0 / 49.0, 1.7),
                (2.0, 1.0 / 27.0, 0.5),
            ],
            hill: (2.4, 1.0 / 95.0, 0.4),
            hill2: (0.7, 1.0 / 31.0, 2.1),
        }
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
        let bank = (curvature * 26.0).clamp(-0.22, 0.22);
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
}
