//! Lightweight CPU particle sprites (tire smoke, dust, sparks, embers, bursts).
//!
//! Inspired by the data-driven effects in SamG-Coder/solstice-racing (MIT); rewritten as a
//! small fixed pool of billboards rendered with premultiplied alpha in `virazh-render`.

use std::cell::Cell;

use glam::Vec3;
use virazh_render::Sprite;

const MAX_PARTICLES: usize = 480;

struct P {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    s0: f32,
    s1: f32,
    rgb: Vec3,
    alpha: f32, // 0 → additive glow, >0 → smoke coverage
    drag: f32,
    ay: f32,
    wisp: f32,
    seed: f32,
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}

pub struct Fx {
    parts: Vec<P>,
    rng: Cell<u32>,
}

impl Fx {
    pub fn new() -> Self {
        Self {
            parts: Vec::with_capacity(MAX_PARTICLES),
            rng: Cell::new(0x9e37_79b9),
        }
    }

    pub fn clear(&mut self) {
        self.parts.clear();
    }

    fn rnd(&self) -> f32 {
        let mut x = self.rng.get();
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng.set(x);
        (x & 0x00ff_ffff) as f32 / 16_777_216.0
    }

    fn range(&self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.rnd()
    }

    /// Stochastic emission count for `rate` particles/second over `dt`.
    fn count(&self, rate_dt: f32) -> usize {
        if rate_dt <= 0.0 {
            return 0;
        }
        let k = rate_dt.floor();
        if self.rnd() < rate_dt - k {
            k as usize + 1
        } else {
            k as usize
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, pos: Vec3, vel: Vec3, life: f32, s0: f32, s1: f32, rgb: Vec3, alpha: f32, drag: f32, ay: f32, wisp: f32) {
        if self.parts.len() >= MAX_PARTICLES {
            return;
        }
        let seed = self.rnd() * 97.0;
        self.parts.push(P { pos, vel, age: 0.0, life, s0, s1, rgb, alpha, drag, ay, wisp, seed });
    }

    /// Continuous drift smoke from the rear wheels.
    #[allow(clippy::too_many_arguments)]
    pub fn drift_emit(&mut self, dt: f32, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3, vd: f32) {
        for _ in 0..self.count(70.0 * dt) {
            let side = if self.rnd() < 0.5 { -0.84 } else { 0.84 };
            let p = pos - fw * 1.7 - right * side + up * 0.2 + right * self.range(-0.25, 0.25);
            let v = -fw * self.range(1.0, 3.6) + right * (self.range(-1.0, 1.0) - vd * 0.16) + up * self.range(1.0, 2.3);
            let warm = self.rnd();
            let rgb = mix3(Vec3::new(0.58, 0.50, 0.68), Vec3::new(0.86, 0.60, 0.56), warm * 0.75);
            let s1 = self.range(1.5, 2.4);
            let life = self.range(0.55, 0.95);
            self.push(p, v, life, 0.30, s1, rgb, 0.30, 2.1, 0.55, 1.0);
        }
    }

    /// Faint road spray / dust kicked up at speed (and a bit more on ramps/landing).
    #[allow(clippy::too_many_arguments)]
    pub fn road_dust(&mut self, dt: f32, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3, speed: f32) {
        let rate = ((speed - 30.0) * 0.8).clamp(0.0, 34.0);
        for _ in 0..self.count(rate * dt) {
            let side = if self.rnd() < 0.5 { -0.86 } else { 0.86 };
            let p = pos - fw * 1.75 - right * side + up * 0.14;
            let v = -fw * self.range(0.8, 2.6) + right * self.range(-0.5, 0.5) + up * self.range(0.25, 0.8);
            let rgb = mix3(Vec3::new(0.55, 0.48, 0.64), Vec3::new(0.80, 0.60, 0.58), self.rnd() * 0.5);
            let s1 = self.range(0.38, 0.66);
            let life = self.range(0.2, 0.34);
            self.push(p, v, life, 0.12, s1, rgb, 0.08, 3.0, 0.25, 0.85);
        }
    }

    /// Exhaust embers while nitro burns.
    #[allow(clippy::too_many_arguments)]
    pub fn nitro_emit(&mut self, dt: f32, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3, perfect: bool) {
        let rate = if perfect { 95.0 } else { 66.0 };
        for _ in 0..self.count(rate * dt) {
            let side = if self.rnd() < 0.5 { -0.42 } else { 0.42 };
            let p = pos - fw * 2.15 + right * side + up * 0.48;
            let v = -fw * self.range(7.0, 14.0)
                + right * self.range(-1.6, 1.6)
                + up * self.range(0.1, 1.6);
            let rgb = if self.rnd() < 0.62 {
                Vec3::new(0.28, 0.95, 1.75) * if perfect { 1.25 } else { 1.0 }
            } else {
                Vec3::new(1.85, 0.78, 0.24)
            };
            let s0 = self.range(0.07, 0.15);
            let life = self.range(0.18, 0.42);
            self.push(p, v, life, s0, 0.01, rgb, 0.0, 0.9, -1.2, 0.0);
        }
    }

    /// Warm floating motes for the menu attract scene.
    pub fn ambient_motes(&mut self, dt: f32, center: Vec3) {
        for _ in 0..self.count(14.0 * dt) {
            let p = center
                + Vec3::new(self.range(-9.0, 9.0), self.range(-0.4, 3.6), self.range(-6.0, 12.0));
            let v = Vec3::new(self.range(-0.3, 0.3), self.range(0.12, 0.45), self.range(-0.2, 0.2));
            let s0 = self.range(0.03, 0.075);
            let rgb = mix3(Vec3::new(1.6, 0.75, 0.28), Vec3::new(0.4, 1.1, 1.5), self.rnd() * 0.35);
            let life = self.range(1.8, 3.2);
            self.push(p, v, life, s0, s0 * 0.6, rgb, 0.0, 0.4, 0.08, 0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn burst_land(&mut self, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3, air: f32) {
        if air < 0.22 {
            return;
        }
        let n = if air > 0.7 { 22 } else { 14 };
        for _ in 0..n {
            let ang = self.range(0.0, std::f32::consts::TAU);
            let (sa, ca) = ang.sin_cos();
            let p = pos - fw * 1.4 + up * 0.18 + right * ca * 1.0 + fw * sa * 1.4;
            let v = right * ca * self.range(2.0, 4.6) + fw * sa * self.range(2.0, 4.6) + up * self.range(0.5, 1.8);
            let rgb = mix3(Vec3::new(0.60, 0.52, 0.70), Vec3::new(0.88, 0.62, 0.56), self.rnd() * 0.7);
            let s1 = self.range(1.7, 2.6);
            let life = self.range(0.45, 0.8);
            self.push(p, v, life, 0.35, s1, rgb, 0.26, 2.4, 0.35, 1.0);
        }
        if air > 0.75 {
            for _ in 0..12 {
                let ang = self.range(0.0, std::f32::consts::TAU);
                let (sa, ca) = ang.sin_cos();
                let p = pos + up * 0.25;
                let v = right * ca * self.range(2.0, 4.5) + fw * sa * self.range(2.0, 4.5) + up * self.range(0.6, 2.2);
                self.push(p, v, self.range(0.35, 0.6), self.range(0.08, 0.16), 0.01, Vec3::new(1.8, 0.95, 0.35), 0.0, 1.5, -2.0, 0.0);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn burst_crash(&mut self, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3) {
        for _ in 0..26 {
            let v = right * self.range(-7.0, 7.0)
                + fw * self.range(-6.0, 4.0)
                + up * self.range(2.0, 9.5);
            let rgb = mix3(Vec3::new(2.2, 1.1, 0.3), Vec3::new(0.5, 1.2, 1.8), self.rnd() * 0.3);
            let s0 = self.range(0.07, 0.17);
            self.push(pos + up * self.range(0.4, 1.1), v, self.range(0.35, 0.75), s0, 0.01, rgb, 0.0, 0.7, -9.0, 0.0);
        }
        for _ in 0..11 {
            let v = right * self.range(-2.2, 2.2) + fw * self.range(-2.5, 1.0) + up * self.range(0.8, 2.6);
            let p = pos + up * self.range(0.3, 1.0);
            self.push(p, v, self.range(0.6, 1.1), 0.35, self.range(1.5, 2.3), Vec3::new(0.24, 0.20, 0.28), 0.34, 2.0, 0.6, 1.0);
        }
    }

    pub fn burst_coin(&mut self, pos: Vec3) {
        for _ in 0..12 {
            let v = Vec3::new(self.range(-3.0, 3.0), self.range(0.4, 3.2), self.range(-3.0, 3.0));
            let s0 = self.range(0.07, 0.15);
            self.push(pos, v, self.range(0.35, 0.65), s0, 0.01, Vec3::new(2.2, 1.55, 0.35), 0.0, 1.3, -2.2, 0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn burst_near_miss(&mut self, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3, side: f32) {
        let side = if side >= 0.0 { 1.0 } else { -1.0 };
        for _ in 0..14 {
            let p = pos + right * side * self.range(1.1, 1.8) + fw * self.range(-1.5, 2.5) + up * self.range(0.2, 1.3);
            let v = -fw * self.range(4.0, 10.0) + right * side * self.range(-0.6, 1.0) + up * self.range(0.1, 1.4);
            let s0 = self.range(0.06, 0.14);
            self.push(p, v, self.range(0.22, 0.45), s0, 0.01, Vec3::new(0.42, 1.25, 1.85), 0.0, 1.0, -0.6, 0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn burst_nitro(&mut self, pos: Vec3, fw: Vec3, right: Vec3, up: Vec3, perfect: bool) {
        let n = if perfect { 30 } else { 16 };
        for _ in 0..n {
            let side = if self.rnd() < 0.5 { -0.42 } else { 0.42 };
            let p = pos - fw * 2.1 + right * side + up * 0.5;
            let v = -fw * self.range(6.0, 15.0) + right * self.range(-2.2, 2.2) + up * self.range(0.1, 2.0);
            let rgb = if self.rnd() < 0.55 { Vec3::new(0.4, 1.2, 2.0) } else { Vec3::new(2.1, 0.85, 0.28) };
            let s0 = self.range(0.09, 0.2);
            self.push(p, v, self.range(0.22, 0.5), s0, 0.01, rgb, 0.0, 0.9, -1.4, 0.0);
        }
        if perfect {
            for _ in 0..10 {
                let p = pos + up * 0.8;
                let v = right * self.range(-3.0, 3.0) + fw * self.range(-4.0, 0.0) + up * self.range(0.8, 2.6);
                self.push(p, v, self.range(0.4, 0.7), self.range(0.3, 0.5), 0.9, Vec3::new(0.45, 0.95, 1.5), 0.12, 1.8, 0.8, 1.0);
            }
        }
    }

    pub fn burst_respawn(&mut self, pos: Vec3, up: Vec3) {
        for _ in 0..16 {
            let a = self.range(0.0, std::f32::consts::TAU);
            let (s, c) = a.sin_cos();
            let p = pos + Vec3::new(c, 0.0, s) * 1.4 + up * self.range(0.3, 1.6);
            let v = Vec3::new(c, 0.24, s) * self.range(1.5, 3.5) + up * 0.6;
            let s0 = self.range(0.08, 0.17);
            self.push(p, v, self.range(0.35, 0.65), s0, 0.01, Vec3::new(0.35, 1.35, 1.9), 0.0, 1.6, 0.2, 0.0);
        }
    }

    pub fn update(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let mut i = 0;
        while i < self.parts.len() {
            let p = &mut self.parts[i];
            p.age += dt;
            if p.age >= p.life {
                self.parts.swap_remove(i);
                continue;
            }
            let damp = 1.0 / (1.0 + p.drag * dt);
            p.vel *= damp;
            p.vel.y += p.ay * dt;
            p.pos += p.vel * dt;
            i += 1;
        }
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        out.clear();
        out.reserve(self.parts.len());
        for p in &self.parts {
            let t = (p.age / p.life).clamp(0.0, 1.0);
            let inv = 1.0 - t;
            let size = p.s0 + (p.s1 - p.s0) * (1.0 - inv * inv);
            let cov = if p.alpha <= 0.0 {
                inv * inv
            } else {
                inv.powf(1.25) * (t / 0.08).clamp(0.0, 1.0)
            };
            if cov <= 0.002 || size <= 0.001 {
                continue;
            }
            out.push(Sprite {
                pos: p.pos,
                size,
                color: [p.rgb.x, p.rgb.y, p.rgb.z, p.alpha * cov],
                seed: p.seed,
                wisp: p.wisp,
            });
        }
    }
}
