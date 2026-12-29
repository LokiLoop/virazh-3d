//! Arcade sprint race simulation: 120 Hz fixed step, track-space physics, AI rivals.

use crate::track::Track;

pub const AI_COUNT: usize = 3;
pub const BASE_VMAX: f32 = 61.0; // 220 km/h
pub const NITRO_VMAX: f32 = 83.0; // 299 km/h
pub const PLAYER_START_NITRO: f32 = 0.2;
pub const COIN_NITRO: f32 = 0.04;
pub const NEAR_MISS_NITRO: f32 = 0.12;
pub const TAKEDOWN_NITRO: f32 = 0.08;
pub const TAKEDOWN_STUN: f32 = 1.6;
/// Knockout: hitting an already-stunned rival wrecks them for longer.
pub const KNOCKOUT_STUN: f32 = 2.6;
pub const KNOCKOUT_WRECK: f32 = 1.8;
pub const KNOCKOUT_NITRO: f32 = 0.06;
/// Smashing a destructible barrier with the car.
pub const SMASH_NITRO: f32 = 0.07;
pub const SMASH_NITRO_BOOST: f32 = 0.03;
pub const CRASH_LOCK: f32 = 1.5;
pub const INVULN_TIME: f32 = 2.2;
/// Collision damage percentage at standstill and at `DAMAGE_MAX_SPEED_KMH` (linear in between).
pub const DAMAGE_MIN_PCT: f32 = 5.0;
pub const DAMAGE_MAX_PCT: f32 = 15.0;
pub const DAMAGE_MAX_SPEED_KMH: f32 = 300.0;
/// The car wrecks only when accumulated damage goes above this threshold.
pub const DAMAGE_WRECK_PCT: f32 = 100.0;
/// Auto-repair: after this many seconds without a collision, heal `DAMAGE_REPAIR_STEP` percent.
pub const DAMAGE_REPAIR_INTERVAL: f32 = 2.0;
pub const DAMAGE_REPAIR_STEP: f32 = 5.0;
/// Seconds between two counted collisions with rivals; also the invulnerability window after impact.
pub const COLLISION_COOLDOWN: f32 = 0.8;
/// Speed retained after a non-lethal collision.
pub const COLLISION_SPEED_KEEP: f32 = 0.72;
/// Sideways impulse applied by a collision: base metres/second plus per m/s of speed.
pub const COLLISION_KNOCK_BASE: f32 = 4.2;
pub const COLLISION_KNOCK_SPEED: f32 = 0.06;
/// Exponential damping of the collision slide (1/s).
pub const SLIDE_DAMP: f32 = 2.6;
/// Full-strength steering yaw rate (rad/s); proportional to speed up to `STEER_FULL_SPEED`
/// and gently tapered toward top speed for Asphalt 8-style high-speed stability.
pub const STEER_RATE: f32 = 2.2;
pub const STEER_FULL_SPEED: f32 = 12.0;
pub const STEER_TAPER_START: f32 = 28.0;
pub const STEER_TOP_TAPER: f32 = 0.72;
/// Asphalt 8 drift: tap brake while steering to enter, tap again or straighten to exit.
/// Drift rotates the car faster (`DRIFT_TURN_K`), costs a little speed and charges nitro.
pub const DRIFT_TURN_K: f32 = 1.5;
pub const DRIFT_ENTER_STEER: f32 = 0.2;
pub const DRIFT_HOLD_STEER: f32 = 0.12;
pub const DRIFT_EXIT_DELAY: f32 = 0.16;
pub const DRIFT_CHARGE_DELAY: f32 = 0.15;
pub const DRIFT_CHARGE_RATE: f32 = 0.12;
/// Visual half-width of the car model incl. wheels; road-edge bounds keep every wheel on the asphalt.
pub const CAR_WHEEL_HALF_W: f32 = 1.02;
/// Visual half-length incl. lights/spoiler, used by the heading-aware road-edge bound.
pub const CAR_VISUAL_HALF_L: f32 = 2.22;
/// Gap kept between the tyres/body and the painted asphalt edge (metres).
pub const ROAD_EDGE_MARGIN: f32 = 0.12;
/// Guardrail slide: turns the heading toward the barrier tangent (never flips it).
pub const WALL_ALIGN_RATE: f32 = 3.0;
/// Small inward rebound factor and cap after a hard wall hit.
pub const WALL_REBOUND_K: f32 = 0.12;
pub const WALL_REBOUND_MAX: f32 = 2.0;
/// Share of the outward impact speed lost when hitting the road-edge barrier.
pub const WALL_HIT_SPEED_LOSS: f32 = 0.55;
/// A hard wall hit (normal impact speed above this) cancels active nitro like A8.
pub const NITRO_BREAK_IMPACT: f32 = 10.0;
/// Wrong-way: speed along the track direction below minus this (m/s), either
/// driving forward against the track or reversing along it.
pub const WRONG_WAY_FLOW: f32 = 2.0;
/// Continuous wrong-way driving before the car is returned to the track (seconds).
pub const WRONG_WAY_TIMEOUT: f32 = 10.0;
pub const BRAKE_DECEL: f32 = 30.0;
/// Reverse gear: holding the brake at a standstill backs the car up to this speed.
pub const REVERSE_ACCEL: f32 = 9.0;
pub const REVERSE_VMAX: f32 = 12.0;
/// How long the brake must stay held at a standstill before reverse engages (seconds).
pub const REVERSE_HOLD_DELAY: f32 = 0.45;
pub const DRIFT_DECEL: f32 = 1.8;
pub const DRIFT_MIN_SPEED: f32 = 22.0;
pub const WRECK_DECEL: f32 = 14.0;
pub const WALL_SCRAPE_DECEL: f32 = 4.5;
pub const NITRO_STAGES: u8 = 3;
pub const NITRO_MIN_STAGE: f32 = 0.12;
pub const CAR_HALF_W: f32 = 1.0;
pub const CAR_HALF_L: f32 = 2.1;
pub const NITRO_MIN_START: f32 = 0.15;
pub const PERFECT_ZONE: f32 = 0.70;
/// Sector split checkpoints split the track into three equal thirds.
pub const SECTOR_COUNT: usize = 2;

/// Performance multipliers derived from the car model and its upgrade levels.
/// Neutral (all 1.0) reproduces the base handling so tests and AI stay unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarTuning {
    pub speed: f32,
    pub accel: f32,
    pub handling: f32,
    pub nitro: f32,
    pub brake: f32,
}

impl Default for CarTuning {
    fn default() -> Self {
        Self { speed: 1.0, accel: 1.0, handling: 1.0, nitro: 1.0, brake: 1.0 }
    }
}

impl CarTuning {
    pub fn clamped(self) -> Self {
        let c = |v: f32| if v.is_finite() { v.clamp(0.6, 1.6) } else { 1.0 };
        Self { speed: c(self.speed), accel: c(self.accel), handling: c(self.handling), nitro: c(self.nitro), brake: c(self.brake) }
    }
}

pub fn sector_split(index: usize, length: f32) -> f32 {
    length * (index as f32 + 1.0) / 3.0
}

/// Damage percentage dealt by one collision at the given speed: 5% at rest, 15% at 300 km/h+.
pub fn collision_damage(speed_kmh: f32) -> f32 {
    let k = (speed_kmh.abs() / DAMAGE_MAX_SPEED_KMH).clamp(0.0, 1.0);
    DAMAGE_MIN_PCT + (DAMAGE_MAX_PCT - DAMAGE_MIN_PCT) * k
}

fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Countdown,
    Racing,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Countdown,
    Go,
    Coin,
    NearMiss,
    Sector,
    Lap,
    NitroStart,
    NitroPerfect,
    NitroEnd,
    Takedown,
    Knockout,
    Smash,
    Scrape,
    Crash,
    WrongWay,
    Respawn,
    Finish,
}

/// Race difficulty: scales rival speed, catch-up, nitro use, lane changes and aggression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
    Extreme,
}

impl Difficulty {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Difficulty::Easy,
            2 => Difficulty::Hard,
            v if v >= 3 => Difficulty::Extreme,
            _ => Difficulty::Normal,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
            Difficulty::Extreme => "extreme",
        }
    }

    pub fn ai_profile(self) -> AiProfile {
        match self {
            Difficulty::Easy => AiProfile {
                speed: 0.88,
                rubber_lo: 0.92,
                rubber_hi: 1.03,
                nitro_skill: 0.0,
                aggression: 0.0,
                dodge: 0.35,
                lane_speed: 4.5,
            },
            Difficulty::Normal => AiProfile {
                speed: 1.0,
                rubber_lo: 0.95,
                rubber_hi: 1.08,
                nitro_skill: 0.0,
                aggression: 0.0,
                dodge: 0.65,
                lane_speed: 6.0,
            },
            Difficulty::Hard => AiProfile {
                speed: 1.04,
                rubber_lo: 0.96,
                rubber_hi: 1.10,
                nitro_skill: 0.55,
                aggression: 0.45,
                dodge: 0.85,
                lane_speed: 7.5,
            },
            Difficulty::Extreme => AiProfile {
                speed: 1.09,
                rubber_lo: 0.98,
                rubber_hi: 1.13,
                nitro_skill: 0.9,
                aggression: 0.85,
                dodge: 1.0,
                lane_speed: 9.0,
            },
        }
    }
}

/// Behaviour weights of the rival driver AI for one difficulty.
#[derive(Clone, Copy, Debug)]
pub struct AiProfile {
    /// Rival top-speed multiplier.
    pub speed: f32,
    /// Rubber-band catch-up range around the player's race distance.
    pub rubber_lo: f32,
    pub rubber_hi: f32,
    /// 0..1 how eagerly the bot saves and fires nitro on straights.
    pub nitro_skill: f32,
    /// 0..1 how actively the bot blocks and rams the player.
    pub aggression: f32,
    /// 0..1 obstacle / coin / overtaking awareness.
    pub dodge: f32,
    /// Max lateral lane-change speed (m/s).
    pub lane_speed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub s: f32,
    pub d: f32,
    /// 0 = barrel, 1 = crate, 2 = roadwork barrier.
    pub kind: u8,
    pub broken: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub value: f32,
}

impl Event {
    fn new(kind: EventKind, value: f32) -> Self {
        Self { kind, value }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub steer: f32,
    pub nitro: bool,
    /// Hold to brake/reverse; tap while steering at speed to enter/exit a drift (A8).
    pub brake: bool,
}

#[derive(Clone, Debug)]
pub struct Racer {
    pub s: f32,
    pub d: f32,
    pub v: f32,
    pub vmax: f32,
    pub color: u8,
    pub lane_phase: f32,
    pub lane_freq: f32,
    pub lane_amp: f32,
    /// Centre of the lane this car follows (metres from track centre).
    pub lane_base: f32,
    pub prev_s: f32,
    /// Knocked down by nitro: stops and recovers before racing again.
    pub stun: f32,
    /// Wrecked visual spin timer after a knockout.
    pub wreck: f32,
    /// Bot nitro meter and remaining boost time.
    pub nitro: f32,
    pub nitro_t: f32,
    /// Chosen lane target, think timer and ram-attack window.
    pub target_d: f32,
    pub think: f32,
    pub attack: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Coin {
    pub s: f32,
    pub d: f32,
    pub taken: bool,
}

#[derive(Clone, Debug)]
pub struct Race {
    pub track: Track,
    pub phase: Phase,
    /// Total laps in the race (1..=99) and the current 1-based lap.
    pub laps: u32,
    pub lap: u32,
    pub time: f32,
    pub countdown: f32,
    last_count: i32,
    pub tuning: CarTuning,
    pub difficulty: Difficulty,
    pub player: Racer,
    pub ai: Vec<Racer>,
    pub coins: Vec<Coin>,
    pub obstacles: Vec<Obstacle>,
    events: Vec<Event>,

    // player-only state
    /// Lateral collision slide speed along track-right (m/s); decays over time.
    pub player_vd: f32,
    /// Car forward heading relative to the track tangent (radians, + = right).
    pub heading: f32,
    pub steer_cur: f32,
    pub nitro: f32,
    pub nitro_active: bool,
    pub nitro_perfect: bool,
    /// Active nitro boost level: 0 off, 1..=3 stacked by repeated presses.
    pub nitro_stage: u8,
    pub nitro_timer: f32,
    nitro_prev: bool,
    brake_prev: bool,
    /// Seconds spent in the current drift and while steering is straightened.
    pub drift_time: f32,
    drift_exit: f32,
    /// True while the car slides along the road-edge barrier.
    wall_contact: bool,
    pub invuln: f32,
    pub wreck_timer: f32,
    /// True while the car is driven against the track direction.
    pub wrong_way: bool,
    /// Seconds spent continuously driving the wrong way (resets in `WRONG_WAY_TIMEOUT`).
    pub wrong_way_time: f32,
    /// Brake hold time at a standstill before reverse engages.
    reverse_hold: f32,
    /// Accumulated crash damage, percent (0..=100). Wreck is triggered only above 100 before clamping.
    pub damage: f32,
    pub repair_timer: f32,
    /// Countdown to the next collision that can deal damage.
    pub hit_cd: f32,
    pub drift: bool,
    /// Total seconds spent drifting and the longest single drift of the run.
    pub drift_total: f32,
    pub drift_best: f32,
    /// Number of Perfect Nitro triggers (start + upgrades) in the run.
    pub perfect_nitros: u32,
    pub near_misses: u32,
    pub knockdowns: u32,
    /// Rival wrecks (second hit on a stunned rival).
    pub knockouts: u32,
    /// Destructible roadside barriers smashed by the player.
    pub smashes: u32,
    pub coins_taken: u32,
    pub finish_time: f32,
    pub finish_place: u32,
    /// Rivals removed by the elimination event mode.
    pub eliminated_ai: u32,
    /// True when the player was knocked out of the elimination event mode.
    pub player_out: bool,
    next_sector: usize,
}

impl Race {
    pub fn new(track: Track) -> Self {
        Self::with_tuning(track, CarTuning::default())
    }

    pub fn with_tuning(track: Track, tuning: CarTuning) -> Self {
        Self::with_tuning_laps(track, tuning, 1)
    }

    pub fn with_tuning_laps(track: Track, tuning: CarTuning, laps: u32) -> Self {
        Self::with_options(track, tuning, laps, Difficulty::Normal)
    }

    pub fn with_options(track: Track, tuning: CarTuning, laps: u32, difficulty: Difficulty) -> Self {
        let tuning = tuning.clamped();
        let length = track.length;
        let mut race = Self {
            track,
            phase: Phase::Countdown,
            laps: laps.clamp(1, 99),
            lap: 1,
            time: 0.0,
            countdown: 3.0,
            last_count: 3,
            tuning,
            difficulty,
            player: Racer {
                s: 0.0,
                d: 0.0,
                v: 0.0,
                vmax: BASE_VMAX * tuning.speed,
                color: 0,
                lane_phase: 0.0,
                lane_freq: 0.0,
                lane_amp: 0.0,
                lane_base: 0.0,
                prev_s: 0.0,
                stun: 0.0,
                wreck: 0.0,
                nitro: 0.0,
                nitro_t: 0.0,
                target_d: 0.0,
                think: 0.0,
                attack: 0.0,
            },
            ai: Vec::new(),
            coins: Vec::new(),
            obstacles: Vec::new(),
            events: vec![Event::new(EventKind::Countdown, 3.0)],
            player_vd: 0.0,
            heading: 0.0,
            steer_cur: 0.0,
            nitro: PLAYER_START_NITRO,
            nitro_active: false,
            nitro_perfect: false,
            nitro_stage: 0,
            nitro_timer: 0.0,
            nitro_prev: false,
            brake_prev: false,
            drift_time: 0.0,
            drift_exit: 0.0,
            wall_contact: false,
            invuln: 0.0,
            wreck_timer: 0.0,
            wrong_way: false,
            wrong_way_time: 0.0,
            reverse_hold: 0.0,
            damage: 0.0,
            repair_timer: 0.0,
            hit_cd: 0.0,
            drift: false,
            drift_total: 0.0,
            drift_best: 0.0,
            perfect_nitros: 0,
            near_misses: 0,
            knockdowns: 0,
            knockouts: 0,
            smashes: 0,
            coins_taken: 0,
            finish_time: 0.0,
            finish_place: 0,
            eliminated_ai: 0,
            player_out: false,
            next_sector: 0,
        };
        let _ = length;

        // Three painted lanes share the full road width: boundaries at ±half/3,
        // so traffic and the starting grid sit in the middle of each lane.
        let h = race.track.half_width;
        let lanes = [-2.0 / 3.0 * h, 2.0 / 3.0 * h, 0.0];
        let vmax = [57.5, 59.0, 60.2];
        let start_s = [6.0, 12.0, 18.0];
        let amp = [0.42, 0.38, 0.30];
        let freq = [0.0060, 0.0044, 0.0074];
        let ph = [0.0, 2.1, 4.2];
        for i in 0..AI_COUNT {
            race.ai.push(Racer {
                s: start_s[i],
                d: lanes[i],
                v: 0.0,
                vmax: vmax[i],
                color: (i + 1) as u8,
                lane_phase: ph[i],
                lane_freq: freq[i],
                lane_amp: amp[i],
                lane_base: lanes[i],
                prev_s: start_s[i],
                stun: 0.0,
                wreck: 0.0,
                nitro: 0.0,
                nitro_t: 0.0,
                target_d: lanes[i],
                think: i as f32 * 0.05,
                attack: 0.0,
            });
        }
        race.generate_coins();
        race.generate_obstacles();
        race
    }

    fn generate_obstacles(&mut self) {
        self.obstacles.clear();
        let len = self.track.length;
        let h = self.track.half_width;
        let d_edge = (h - CAR_WHEEL_HALF_W - ROAD_EDGE_MARGIN - 0.05).max(1.0);
        // Roadworks sit on the outer shoulder of the lanes, repeating every lap (max 10 laps).
        for lap in 0..self.laps.min(10) {
            let mut k = 0usize;
            let mut s = 110.0f32;
            while s < len - 45.0 {
                if k % 2 == 0 {
                    let side = if (k / 2) % 2 == 0 { 1.0 } else { -1.0 };
                    let kind = ((k / 2) % 3) as u8;
                    self.obstacles.push(Obstacle {
                        s: lap as f32 * len + s,
                        d: side * (d_edge - 0.15 * kind as f32),
                        kind,
                        broken: false,
                    });
                }
                k += 1;
                s += 62.0;
            }
        }
    }

    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
    }

    fn generate_coins(&mut self) {
        self.coins.clear();
        let len = self.track.length;
        // Coins repeat every lap (capped so a huge lap count stays light).
        let h = self.track.half_width;
        for lap in 0..self.laps.min(20) {
            let mut k = 0;
            let mut s = 70.0f32;
            while s < len - 30.0 {
                let lane = [-2.0 / 3.0 * h, 0.0, 2.0 / 3.0 * h][(k as usize) % 3];
                let d = lane + ((k as f32) * 1.7).sin() * 0.4;
                self.coins.push(Coin { s: lap as f32 * len + s, d, taken: false });
                k += 1;
                s += 36.0;
            }
        }
    }

    /// Lateral limit for AI, the start grid and a car aligned with the track tangent.
    pub fn max_d(&self) -> f32 {
        (self.track.half_width - CAR_WHEEL_HALF_W - ROAD_EDGE_MARGIN).max(0.4)
    }

    /// Heading-aware lateral limit for the player: the whole rotated body and all four
    /// wheels stay on the asphalt at any yaw angle.
    pub fn lateral_limit(&self) -> f32 {
        let (sh, ch) = self.heading.sin_cos();
        let extent = CAR_WHEEL_HALF_W * ch.abs() + CAR_VISUAL_HALF_L * sh.abs();
        (self.track.half_width - ROAD_EDGE_MARGIN - extent).max(0.4)
    }

    /// True if the car centre is beyond the safe on-road lateral limit.
    pub fn offroad(&self) -> bool {
        self.player.d.abs() > self.lateral_limit() + 1e-4
    }

    /// Seconds left before the automatic return to the track while driving the wrong way.
    pub fn wrong_way_remaining(&self) -> f32 {
        if self.wrong_way {
            (WRONG_WAY_TIMEOUT - self.wrong_way_time).max(0.0)
        } else {
            0.0
        }
    }

    pub fn place(&self) -> u32 {
        1 + self.ai.iter().filter(|a| a.s > self.player.s).count() as u32
    }

    pub fn progress(&self) -> f32 {
        (self.player.s / (self.track.length * self.laps as f32)).clamp(0.0, 1.0)
    }

    pub fn speed_kmh(&self) -> f32 {
        self.player.v.abs() * 3.6
    }

    /// True while the car scrapes along the road-edge barrier.
    pub fn scraping(&self) -> bool {
        self.wall_contact
    }

    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn step(&mut self, dt: f32, input: Input) {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }
        match self.phase {
            Phase::Countdown => {
                self.countdown -= dt;
                if self.countdown <= 0.0 {
                    self.countdown = 0.0;
                    self.phase = Phase::Racing;
                    self.events.push(Event::new(EventKind::Go, 0.0));
                } else {
                    let n = self.countdown.ceil() as i32;
                    if n != self.last_count {
                        self.last_count = n;
                        self.events.push(Event::new(EventKind::Countdown, n as f32));
                    }
                }
            }
            Phase::Racing => {
                self.time += dt;
                self.update_ai(dt);
                self.update_player(dt, input);
                let length = self.track.length;
                if self.phase == Phase::Racing {
                    while self.lap < self.laps && self.player.s >= length * self.lap as f32 {
                        self.lap += 1;
                        self.next_sector = 0;
                        self.events.push(Event::new(EventKind::Lap, self.lap as f32));
                    }
                    let lap_base = length * (self.lap - 1) as f32;
                    while self.phase == Phase::Racing
                        && self.next_sector < SECTOR_COUNT
                        && self.player.s >= lap_base + sector_split(self.next_sector, length)
                    {
                        self.events.push(Event::new(EventKind::Sector, self.time));
                        self.next_sector += 1;
                    }
                }
                if self.phase == Phase::Racing && self.player.s >= length * self.laps as f32 {
                    self.finish();
                }
            }
            Phase::Finished => {
                self.update_ai(dt);
                // player coasts to a stop along the current heading
                self.player.v = (self.player.v - 12.0 * dt).max(0.0);
                self.player_vd *= (1.0 - 3.0 * dt).max(0.0);
                self.integrate_position(dt);
            }
        }
    }

    /// Moves the car along its own heading in track coordinates. Curvature only rotates the
    /// track frame, so with zero steering the world heading stays straight.
    fn integrate_position(&mut self, dt: f32) {
        let h = self.heading;
        let (sh, ch) = h.sin_cos();
        let s0 = self.player.s;
        let d0 = self.player.d;
        let k0 = self.track.frame(s0).curvature;
        // Metric of a parallel offset line: moving along s at lateral offset d covers (1 - k*d) per unit.
        let denom = (1.0 - k0 * d0).max(0.35);
        let ds = self.player.v * ch * dt / denom;
        let s1 = s0 + ds;
        let k1 = self.track.frame(s1).curvature;
        let k = 0.5 * (k0 + k1);
        self.heading = wrap_angle(h - k * ds);
        let mut nd = d0 + (self.player.v * sh + self.player_vd) * dt;
        let limit = self.lateral_limit();
        let mut contact = false;
        if nd.abs() > limit {
            let sign = nd.signum();
            nd = sign * limit;
            let lat_speed = self.player.v * sh + self.player_vd;
            if lat_speed * sign > 0.0 {
                // Guardrail slide (A8): never flip the heading. Steer the nose toward
                // the barrier tangent, scrub the outward slide and lose speed to
                // the hit (once) plus continuous scrape drag.
                contact = true;
                let impact = lat_speed.abs();
                let strong = !self.wall_contact;
                // Slide along the barrier: rotate toward the nearest along-track heading
                // (0 facing forward, ±PI while wrong-way/reversing), never flip through.
                let target = if self.heading.cos() >= 0.0 {
                    0.0
                } else if self.heading >= 0.0 {
                    std::f32::consts::PI
                } else {
                    -std::f32::consts::PI
                };
                let diff = wrap_angle(target - self.heading);
                let align = (WALL_ALIGN_RATE * dt).min(diff.abs());
                self.heading = wrap_angle(self.heading + diff.signum() * align);
                if strong {
                    self.player_vd = -sign * (impact * WALL_REBOUND_K).min(WALL_REBOUND_MAX);
                    if impact > 3.0 {
                        self.events.push(Event::new(EventKind::Scrape, impact));
                    }
                } else {
                    self.player_vd = 0.0;
                }
                let mut drag = WALL_SCRAPE_DECEL * dt;
                if strong {
                    drag += impact * WALL_HIT_SPEED_LOSS;
                }
                if self.nitro_active && strong && impact > NITRO_BREAK_IMPACT {
                    self.nitro_active = false;
                    self.nitro_perfect = false;
                    self.nitro_stage = 0;
                    self.events.push(Event::new(EventKind::NitroEnd, 0.0));
                }
                let vdir = if self.player.v < 0.0 { -1.0 } else { 1.0 };
                let loss = drag.min(self.player.v.abs());
                self.player.v -= vdir * loss;
            }
            let limit_after = self.lateral_limit();
            nd = nd.clamp(-limit_after, limit_after);
        }
        self.wall_contact = contact;
        self.player.s = s1;
        self.player.d = nd;
    }

    /// Puts the car back on the track centreline facing forward; shared by crash
    /// respawn (`reset_damage = true`, event value 0) and wrong-way recovery (value 1).
    fn respawn(&mut self, speed: f32, reset_damage: bool) {
        self.player.v = speed;
        self.player.d = 0.0;
        self.heading = 0.0;
        self.player_vd = 0.0;
        self.steer_cur = 0.0;
        self.nitro_active = false;
        self.nitro_perfect = false;
        self.nitro_stage = 0;
        self.drift = false;
        self.drift_time = 0.0;
        self.drift_exit = 0.0;
        self.wall_contact = false;
        self.hit_cd = 0.0;
        self.wrong_way = false;
        self.wrong_way_time = 0.0;
        self.reverse_hold = 0.0;
        if reset_damage {
            self.damage = 0.0;
            self.repair_timer = 0.0;
        }
        self.invuln = INVULN_TIME;
        self.events
            .push(Event::new(EventKind::Respawn, if reset_damage { 0.0 } else { 1.0 }));
    }

    /// True while the car moves against the track direction (forward wrong way or reversing).
    fn driving_wrong_way(&self) -> bool {
        self.player.v * self.heading.cos() < -WRONG_WAY_FLOW
    }

    /// Tracks wrong-way driving; returns true once the car was auto-recovered.
    fn update_wrong_way(&mut self, dt: f32) -> bool {
        let wrong = self.driving_wrong_way();
        if !wrong {
            self.wrong_way = false;
            self.wrong_way_time = 0.0;
            return false;
        }
        if !self.wrong_way {
            self.wrong_way = true;
            self.wrong_way_time = 0.0;
            self.events.push(Event::new(EventKind::WrongWay, WRONG_WAY_TIMEOUT));
        }
        self.wrong_way_time += dt;
        if self.wrong_way_time >= WRONG_WAY_TIMEOUT {
            self.respawn(20.0, false);
            return true;
        }
        false
    }

    fn wreck(&mut self) {
        self.wreck_timer = CRASH_LOCK;
        self.player_vd = 0.0;
        self.nitro_active = false;
        self.nitro_perfect = false;
        self.nitro_stage = 0;
        self.drift = false;
        self.drift_time = 0.0;
        self.drift_exit = 0.0;
        self.wall_contact = false;
        self.hit_cd = 0.0;
        self.repair_timer = 0.0;
        self.wrong_way = false;
        self.wrong_way_time = 0.0;
        self.reverse_hold = 0.0;
    }

    fn finish(&mut self) {
        self.phase = Phase::Finished;
        self.finish_time = self.time;
        self.finish_place = self.place();
        self.nitro_active = false;
        self.nitro_perfect = false;
        self.nitro_stage = 0;
        self.drift = false;
        self.drift_time = 0.0;
        self.drift_exit = 0.0;
        self.wall_contact = false;
        self.wrong_way = false;
        self.wrong_way_time = 0.0;
        self.events
            .push(Event::new(EventKind::Finish, self.finish_place as f32));
    }

    /// Ends the race immediately with the current standings (event timer).
    pub fn finish_now(&mut self) {
        if self.phase == Phase::Racing {
            self.finish();
        }
    }

    /// Elimination event tick: drops the trailing rival, or ends the race when the player is last
    /// or the last rival is gone. Returns 0 = rival removed, 1 = player out, 2 = all rivals out
    /// (win), 3 = no-op (not racing / no rivals).
    pub fn elimination_tick(&mut self) -> i32 {
        if self.phase != Phase::Racing || self.ai.is_empty() {
            return 3;
        }
        let mut worst = 0usize;
        for i in 1..self.ai.len() {
            if self.ai[i].s < self.ai[worst].s {
                worst = i;
            }
        }
        if self.player.s <= self.ai[worst].s {
            self.player_out = true;
            self.finish();
            return 1;
        }
        self.ai.remove(worst);
        self.eliminated_ai += 1;
        if self.ai.is_empty() {
            self.finish();
            return 2;
        }
        0
    }

    fn update_ai(&mut self, dt: f32) {
        let p_s = self.player.s;
        let p_d = self.player.d;
        let max_d = self.max_d();
        let finished = self.phase == Phase::Finished;
        let profile = self.difficulty.ai_profile();
        let racing = self.phase == Phase::Racing;
        let snapshot: Vec<(f32, f32, f32)> = self.ai.iter().map(|a| (a.s, a.d, a.v)).collect();
        let len = self.track.length;
        for i in 0..self.ai.len() {
            {
                let ai = &mut self.ai[i];
                if ai.wreck > 0.0 {
                    ai.wreck = (ai.wreck - dt).max(0.0);
                }
                if ai.attack > 0.0 {
                    ai.attack = (ai.attack - dt).max(0.0);
                }
                if ai.stun > 0.0 {
                    ai.stun = (ai.stun - dt).max(0.0);
                    ai.v = (ai.v - 28.0 * dt).max(0.0);
                    // Wrecked car slides toward the edge while spinning.
                    let slide = (ai.lane_phase.sin() * 2.2 + ai.d.signum() * 1.4) * dt;
                    ai.d = (ai.d + slide).clamp(-max_d, max_d);
                    ai.s += ai.v * dt;
                    ai.prev_s = ai.s;
                    continue;
                }
                ai.think -= dt;
                // Human-like bot: every think tick it picks a lane — dodge roadworks,
                // grab coins, overtake slower traffic, and when aggressive block or ram the player.
                if ai.think <= 0.0 {
                    ai.think = 0.20 + 0.06 * (1.0 + ai.lane_phase.sin());
                    let wobble = (ai.s * ai.lane_freq + ai.lane_phase).sin() * ai.lane_amp;
                    let mut target = ai.lane_base + wobble;
                    let look = 22.0 + ai.v.max(30.0) * 0.40;
                    let mut obs: Option<(f32, f32)> = None;
                    let lo_d = ai.d.min(ai.target_d).min(ai.lane_base) - 2.4;
                    let hi_d = ai.d.max(ai.target_d).max(ai.lane_base) + 2.4;
                    for o in &self.obstacles {
                        if o.broken {
                            continue;
                        }
                        let ds = o.s - ai.s;
                        if ds > -1.5
                            && ds < look
                            && o.d >= lo_d
                            && o.d <= hi_d
                            && obs.map_or(true, |(bd, _)| ds < bd)
                        {
                            obs = Some((ds, o.d));
                        }
                    }
                    let mut attacking = false;
                    if let Some((_, od)) = obs {
                        let away = if od >= 0.0 { od - 3.3 } else { od + 3.3 };
                        let k = 0.5 + 0.5 * profile.dodge;
                        target = target * (1.0 - k) + away * k;
                    } else if racing && profile.aggression > 0.0 {
                        let gap = p_s - ai.s;
                        // block the player behind, ram alongside/ahead
                        if gap.abs() < 13.0 || (gap > -24.0 && gap < 0.0 && profile.aggression > 0.3) {
                            target = p_d;
                            if gap.abs() < 13.0 && ai.v > 12.0 {
                                ai.attack = 0.55;
                                attacking = true;
                            }
                        }
                    }
                    if !attacking {
                        let mut coin: Option<(f32, f32)> = None;
                        let coin_look = look * (0.55 + 0.45 * profile.dodge);
                        for c in &self.coins {
                            if c.taken {
                                continue;
                            }
                            let ds = c.s - ai.s;
                            if ds > 2.0
                                && ds < coin_look
                                && (c.d - ai.d).abs() < 3.0
                                && coin.map_or(true, |(bd, _)| ds < bd)
                            {
                                coin = Some((ds, c.d));
                            }
                        }
                        if let Some((_, cd)) = coin {
                            target = target * 0.35 + cd * 0.65;
                        }
                        // overtake a slower car ahead on hard / extreme
                        if obs.is_none() && racing && profile.speed > 1.0 {
                            let mut pass = None;
                            for (j, &(os, od, ov)) in snapshot.iter().enumerate() {
                                if j == i {
                                    continue;
                                }
                                let ds = os - ai.s;
                                if ds > 2.0 && ds < 16.0 && ov < ai.v - 1.0 && (od - ai.d).abs() < 2.1 {
                                    pass = Some(od);
                                }
                            }
                            if let Some(od) = pass {
                                target = od + if od >= 0.0 { -2.8 } else { 2.8 };
                            }
                        }
                        // Calm bots go around the player instead of rear-ending them.
                        if obs.is_none() && racing && profile.aggression <= 0.3 {
                            let gap = p_s - ai.s;
                            if gap > 0.0 && gap < 20.0 && (p_d - ai.d).abs() < 3.0 {
                                let dir = if ai.d <= p_d { -1.0 } else { 1.0 };
                                target = p_d + dir * 3.0;
                            }
                        }
                    }
                    ai.target_d = target.clamp(-max_d, max_d);
                }
                let step = profile.lane_speed * dt;
                let diff = (ai.target_d - ai.d).clamp(-step, step);
                ai.d = (ai.d + diff).clamp(-max_d, max_d);

                if finished {
                    ai.v = (ai.v - 8.0 * dt).max(8.0);
                    ai.nitro_t = 0.0;
                } else {
                    // Nitro: bots save it from time and coins, then fire on straights.
                    if ai.nitro_t > 0.0 {
                        ai.nitro_t = (ai.nitro_t - dt).max(0.0);
                    } else {
                        ai.nitro = (ai.nitro + dt * (0.012 + 0.045 * profile.nitro_skill)).min(1.0);
                        let straight = self.track.frame(ai.s.rem_euclid(len)).curvature.abs() < 0.0045;
                        if profile.nitro_skill > 0.0 && straight && ai.nitro >= 0.5 && ai.v > 25.0 {
                            ai.nitro -= 0.5;
                            ai.nitro_t = 2.4;
                        }
                    }
                    let rubber = (1.0 + (p_s - ai.s) / 260.0)
                        .clamp(profile.rubber_lo, profile.rubber_hi);
                    let boost = if ai.nitro_t > 0.0 { 1.16 } else { 1.0 };
                    let target = ai.vmax * profile.speed * rubber * boost;
                    if ai.v < target {
                        let mut a = 12.0 * (1.0 - ai.v / target).max(0.0).powf(0.6) + 1.0;
                        if ai.nitro_t > 0.0 {
                            a *= 1.55;
                        }
                        ai.v = (ai.v + a * dt).min(target);
                    } else {
                        ai.v -= (ai.v - target) * (1.2 * dt).min(1.0);
                    }
                }
                ai.s += ai.v * dt;
                ai.prev_s = ai.s;
            }
            // Bot picks up coins and crashes through roadworks it did not dodge.
            let ai = &mut self.ai[i];
            if ai.stun <= 0.0 {
                let (as_, ad) = (ai.s, ai.d);
                let mut gain = 0.0f32;
                let mut wrecked = false;
                for c in &mut self.coins {
                    if !c.taken && (c.s - as_).abs() < 2.2 && (c.d - ad).abs() < 1.8 {
                        c.taken = true;
                        gain += 0.12;
                    }
                }
                for o in &mut self.obstacles {
                    if !o.broken
                        && (o.s - as_).abs() < 2.2
                        && (o.d - ad).abs() < 1.5
                        && ai.v > 6.0
                    {
                        o.broken = true;
                        wrecked = true;
                    }
                }
                ai.nitro = (ai.nitro + gain).min(1.0);
                if wrecked {
                    ai.v *= 0.8;
                    ai.stun = 0.6;
                }
            }
        }
        self.resolve_ai_rams(profile);
    }

    /// Aggressive rivals that reached the player nudge/wreck them like a human rival would.
    fn resolve_ai_rams(&mut self, profile: AiProfile) {
        if profile.aggression <= 0.0
            || self.phase != Phase::Racing
            || self.wreck_timer > 0.0
            || self.invuln > 0.0
            || self.hit_cd > 0.0
        {
            return;
        }
        for i in 0..self.ai.len() {
            let ai = &self.ai[i];
            if ai.attack <= 0.0 || ai.stun > 0.0 {
                continue;
            }
            let ds = ai.s - self.player.s;
            let dd = ai.d - self.player.d;
            if ds.abs() >= CAR_HALF_L * 2.0 || dd.abs() >= CAR_HALF_W * 2.0 - 0.1 {
                continue;
            }
            if self.nitro_active {
                // Nitro shields the player: the attacking rival gets wrecked instead.
                let side = ai.d - self.player.d;
                let ai = &mut self.ai[i];
                ai.stun = KNOCKOUT_STUN;
                ai.wreck = KNOCKOUT_WRECK;
                ai.v *= 0.08;
                ai.attack = 0.0;
                self.knockdowns += 1;
                self.knockouts += 1;
                self.nitro = (self.nitro + TAKEDOWN_NITRO + KNOCKOUT_NITRO).min(1.0);
                self.events.push(Event::new(EventKind::Knockout, side));
                continue;
            }
            let dmg = (4.0 + 9.0 * profile.aggression) * (ai.v / 55.0).clamp(0.5, 1.25);
            self.hit_cd = COLLISION_COOLDOWN;
            self.repair_timer = 0.0;
            self.events.push(Event::new(EventKind::Crash, dmg));
            self.ai[i].attack = 0.0;
            self.ai[i].v *= 0.9;
            let total = self.damage + dmg;
            if total > DAMAGE_WRECK_PCT {
                self.damage = DAMAGE_WRECK_PCT;
                self.wreck();
            } else {
                self.damage = total;
                let side = -dd.signum();
                self.player.v *= 0.88;
                self.player_vd = side * (COLLISION_KNOCK_BASE + self.player.v * COLLISION_KNOCK_SPEED);
                self.drift = false;
                self.drift_time = 0.0;
                self.drift_exit = 0.0;
            }
            break;
        }
    }

    fn update_player(&mut self, dt: f32, input: Input) {
        if self.wreck_timer > 0.0 {
            self.wreck_timer -= dt;
            self.nitro_prev = input.nitro;
            self.brake_prev = input.brake;
            self.steer_cur += (0.0 - self.steer_cur) * (8.0 * dt).min(1.0);
            // Wrecked car tumbles on with decaying speed, then respawns on track.
            self.player.v = (self.player.v - WRECK_DECEL * dt).max(0.0);
            self.player_vd *= (1.0 - 4.0 * dt).max(0.0);
            self.integrate_position(dt);
            if self.wreck_timer <= 0.0 {
                self.wreck_timer = 0.0;
                self.respawn(20.0, true);
            }
            return;
        }
        if self.invuln > 0.0 {
            self.invuln = (self.invuln - dt).max(0.0);
        }
        if self.hit_cd > 0.0 {
            self.hit_cd = (self.hit_cd - dt).max(0.0);
        }
        // Auto-repair: clean driving heals damage in fixed steps at a fixed interval;
        // driving the wrong way does not count as clean driving.
        if self.damage > 0.0 && !self.driving_wrong_way() {
            self.repair_timer += dt;
            if self.repair_timer >= DAMAGE_REPAIR_INTERVAL {
                self.repair_timer -= DAMAGE_REPAIR_INTERVAL;
                self.damage = (self.damage - DAMAGE_REPAIR_STEP).max(0.0);
                if self.damage <= 0.0 {
                    self.repair_timer = 0.0;
                }
            }
        } else {
            self.repair_timer = 0.0;
        }

        let steer_in = input.steer.clamp(-1.0, 1.0);
        self.steer_cur += (steer_in - self.steer_cur) * (12.0 * dt).min(1.0);

        // nitro: rising edge starts boost, repeated presses stack up to 3 levels.
        // A press inside the sweet spot (>= PERFECT_ZONE) turns the boost into
        // Perfect Nitro: stronger acceleration/top speed and a longer timer.
        let pressed = input.nitro && !self.nitro_prev;
        self.nitro_prev = input.nitro;
        if pressed {
            let sweet = self.nitro >= PERFECT_ZONE;
            if !self.nitro_active && self.nitro >= NITRO_MIN_START {
                self.nitro_active = true;
                self.nitro_stage = 1;
                self.nitro_perfect = sweet;
                self.nitro_timer = if self.nitro_perfect { 4.0 } else { 3.2 };
                self.drift = false;
                self.drift_time = 0.0;
                self.drift_exit = 0.0;
                let kind = if self.nitro_perfect { EventKind::NitroPerfect } else { EventKind::NitroStart };
                if self.nitro_perfect {
                    self.perfect_nitros += 1;
                }
                self.events.push(Event::new(kind, self.nitro));
            } else if self.nitro_active && self.nitro_stage < NITRO_STAGES && self.nitro >= NITRO_MIN_STAGE {
                self.nitro_stage += 1;
                if sweet && !self.nitro_perfect {
                    self.nitro_perfect = true;
                    self.nitro_timer += 0.8;
                    self.perfect_nitros += 1;
                    self.events.push(Event::new(EventKind::NitroPerfect, self.nitro));
                }
                self.nitro_timer += if self.nitro_perfect { 1.6 } else { 1.2 };
                self.events.push(Event::new(EventKind::NitroStart, self.nitro_stage as f32));
            } else if self.nitro_active && self.nitro_stage >= NITRO_STAGES && sweet && !self.nitro_perfect {
                self.nitro_perfect = true;
                self.nitro_timer += 0.8;
                self.perfect_nitros += 1;
                self.events.push(Event::new(EventKind::NitroPerfect, self.nitro));
            }
        }

        if self.nitro_active {
            let drain = (0.20 + 0.08 * self.nitro_stage as f32) * (2.0 - self.tuning.nitro).clamp(0.35, 1.4);
            self.nitro -= dt * drain;
            self.nitro_timer -= dt;
            if self.nitro <= 0.0 || self.nitro_timer <= 0.0 {
                self.nitro = self.nitro.max(0.0);
                self.nitro_active = false;
                self.nitro_perfect = false;
                self.nitro_stage = 0;
                self.events.push(Event::new(EventKind::NitroEnd, 0.0));
            }
        }

        // drift (A8): tap brake while steering at speed to enter; tap brake again
        // or straighten the wheel to exit. Nitro press exits drift, drift charges nitro.
        let brake_pressed = input.brake && !self.brake_prev;
        self.brake_prev = input.brake;
        if brake_pressed {
            if self.drift {
                self.drift = false;
                self.drift_time = 0.0;
                self.drift_exit = 0.0;
            } else if !self.nitro_active
                && self.player.v > DRIFT_MIN_SPEED
                && steer_in.abs() >= DRIFT_ENTER_STEER
            {
                self.drift = true;
                self.drift_time = 0.0;
                self.drift_exit = 0.0;
            }
        }
        if self.drift {
            if self.nitro_active || self.player.v <= DRIFT_MIN_SPEED * 0.85 || self.player.v < 0.0 {
                self.drift = false;
                self.drift_time = 0.0;
                self.drift_exit = 0.0;
            } else {
                self.drift_time += dt;
                self.drift_total += dt;
                self.drift_best = self.drift_best.max(self.drift_time);
                if steer_in.abs() < DRIFT_HOLD_STEER {
                    self.drift_exit += dt;
                    if self.drift_exit >= DRIFT_EXIT_DELAY {
                        self.drift = false;
                        self.drift_time = 0.0;
                        self.drift_exit = 0.0;
                    }
                } else {
                    self.drift_exit = 0.0;
                }
            }
        }

        // longitudinal
        let tun = self.tuning;
        let base_vmax = BASE_VMAX * tun.speed;
        let nitro_k = 1.0 + (tun.nitro - 1.0) * 0.45;
        let stage_vmax = match self.nitro_stage {
            2 => NITRO_VMAX * tun.speed * nitro_k + 5.0,
            3 => NITRO_VMAX * tun.speed * nitro_k + 10.0,
            _ => NITRO_VMAX * tun.speed * nitro_k,
        };
        let vmax = if self.nitro_active {
            stage_vmax * if self.nitro_perfect { 1.02 } else { 1.0 }
        } else {
            base_vmax
        };
        if input.brake && !self.drift {
            if self.player.v > 0.0 {
                self.player.v = (self.player.v - BRAKE_DECEL * tun.brake * dt).max(0.0);
                self.reverse_hold = 0.0;
            } else {
                // Keep holding the brake at a standstill to back up slowly.
                self.reverse_hold += dt;
                if self.reverse_hold >= REVERSE_HOLD_DELAY {
                    self.player.v = (self.player.v - REVERSE_ACCEL * dt).max(-REVERSE_VMAX);
                }
            }
        } else if self.drift {
            self.player.v = (self.player.v - DRIFT_DECEL * dt).max(0.0);
            if self.drift_time >= DRIFT_CHARGE_DELAY {
                self.nitro = (self.nitro + DRIFT_CHARGE_RATE * dt).min(1.0);
            }
            self.reverse_hold = 0.0;
        } else if self.player.v < vmax {
            self.reverse_hold = 0.0;
            let ratio = (self.player.v / vmax).clamp(0.0, 1.0);
            let mut a = (13.0 * (1.0 - ratio).powf(0.55) + 1.2) * tun.accel;
            if self.nitro_active {
                let stage_a = match self.nitro_stage {
                    2 => 10.5,
                    3 => 13.0,
                    _ => 8.0,
                };
                a += stage_a * tun.accel * if self.nitro_perfect { 1.25 } else { 1.0 };
            }
            self.player.v = (self.player.v + a * dt).min(vmax);
        } else if self.player.v > vmax {
            self.player.v = (self.player.v - 7.0 * dt).max(vmax);
            self.reverse_hold = 0.0;
        }
        // Manual steering: rotate the car's own heading; releasing the wheel keeps it straight.
        // Steering authority ramps up from standstill and tapers near top speed (A8 curve).
        let speed_abs = self.player.v.abs();
        let speed_steer = (speed_abs / STEER_FULL_SPEED).clamp(0.0, 1.0);
        let high_speed = ((speed_abs - STEER_TAPER_START) / (NITRO_VMAX - STEER_TAPER_START)).clamp(0.0, 1.0);
        let speed_taper = 1.0 - (1.0 - STEER_TOP_TAPER) * high_speed;
        let turn_scale = if self.drift {
            DRIFT_TURN_K * (0.5 + 0.5 * tun.handling)
        } else {
            1.0
        };
        let travel_dir = if self.player.v < 0.0 { -1.0 } else { 1.0 };
        let turn = self.steer_cur * STEER_RATE * tun.handling * turn_scale * speed_steer * speed_taper * travel_dir;
        self.heading = wrap_angle(self.heading + turn * dt);
        if self.player_vd != 0.0 {
            self.player_vd *= (1.0 - SLIDE_DAMP * dt).max(0.0);
        }

        let prev_s = self.player.s;
        self.integrate_position(dt);
        if self.update_wrong_way(dt) {
            return;
        }

        // coins
        {
            let s = self.player.s;
            let d = self.player.d;
            let nitro = &mut self.nitro;
            let count = &mut self.coins_taken;
            let events = &mut self.events;
            for c in &mut self.coins {
                if !c.taken && (c.s - s).abs() < 2.2 && (c.d - d).abs() < 1.8 {
                    c.taken = true;
                    *count += 1;
                    *nitro = (*nitro + COIN_NITRO).min(1.0);
                    events.push(Event::new(EventKind::Coin, 0.0));
                }
            }
        }

        // destructible roadworks: smash through, gain nitro, tiny drag unless boosting
        {
            let s = self.player.s;
            let d = self.player.d;
            let fast = self.player.v > 6.0;
            let mut smashed: Option<u8> = None;
            for o in &mut self.obstacles {
                if !o.broken && fast && (o.s - s).abs() < 2.0 && (o.d - d).abs() < 1.45 {
                    o.broken = true;
                    smashed = Some(o.kind);
                    break;
                }
            }
            if let Some(kind) = smashed {
                self.smashes += 1;
                let gain = if self.nitro_active { SMASH_NITRO_BOOST } else { SMASH_NITRO };
                self.nitro = (self.nitro + gain).min(1.0);
                if !self.nitro_active {
                    self.player.v *= 0.95;
                }
                self.events.push(Event::new(EventKind::Smash, kind as f32));
            }
        }

        // collisions + near misses with rivals
        let p_s = self.player.s;
        let p_d = self.player.d;
        let p_prev = prev_s;
        let mut impact: Option<(f32, f32)> = None;
        let mut near: Option<f32> = None;
        let mut takedown: Option<usize> = None;
        let mut knockout: Option<usize> = None;
        for i in 0..self.ai.len() {
            let ai_s = self.ai[i].s;
            let ai_prev = self.ai[i].prev_s;
            let dd = self.ai[i].d - p_d;
            if (ai_s - p_s).abs() < CAR_HALF_L * 2.0 + 0.1
                && dd.abs() < CAR_HALF_W * 2.0 - 0.15
            {
                if self.ai[i].stun > 0.0 {
                    // Second hit on a knocked-down rival: knockout (wrecked for longer).
                    if self.ai[i].wreck <= 0.0 && self.player.v > 22.0 {
                        knockout = Some(i);
                    }
                } else if self.nitro_active {
                    // Nitro shockwave: rivals are knocked down instead of damaging the player.
                    takedown = Some(i);
                } else if self.invuln <= 0.0 && self.hit_cd <= 0.0 {
                    let dmg = collision_damage(self.speed_kmh());
                    let side = if dd >= 0.0 { -1.0 } else { 1.0 };
                    impact = Some((dmg, side));
                    break;
                }
            }
            if ai_prev > p_prev && ai_s <= p_s && dd.abs() < 2.8 {
                near = Some(dd.signum());
            }
        }
        if let Some((dmg, side)) = impact {
            self.hit_cd = COLLISION_COOLDOWN;
            self.repair_timer = 0.0;
            let total = self.damage + dmg;
            self.events.push(Event::new(EventKind::Crash, dmg));
            if total > DAMAGE_WRECK_PCT {
                self.damage = DAMAGE_WRECK_PCT;
                self.wreck();
            } else {
                self.damage = total;
                let knock = COLLISION_KNOCK_BASE + self.player.v * COLLISION_KNOCK_SPEED;
                self.player.v *= COLLISION_SPEED_KEEP;
                self.player_vd = side * knock;
                self.drift = false;
                self.drift_time = 0.0;
                self.drift_exit = 0.0;
            }
        } else {
            if let Some(i) = knockout {
                let side = (self.ai[i].d - p_d).signum();
                let ai = &mut self.ai[i];
                ai.stun = KNOCKOUT_STUN;
                ai.wreck = KNOCKOUT_WRECK;
                ai.v *= 0.08;
                ai.attack = 0.0;
                self.knockouts += 1;
                self.nitro = (self.nitro + KNOCKOUT_NITRO).min(1.0);
                self.player.v *= 0.95;
                self.events.push(Event::new(EventKind::Knockout, side));
            } else if let Some(i) = takedown {
                let side = (self.ai[i].d - p_d).signum();
                let ai = &mut self.ai[i];
                ai.stun = TAKEDOWN_STUN;
                ai.wreck = 0.8;
                ai.v *= 0.2;
                ai.attack = 0.0;
                self.knockdowns += 1;
                self.nitro = (self.nitro + TAKEDOWN_NITRO).min(1.0);
                self.events.push(Event::new(EventKind::Takedown, side));
            }
            if let Some(side) = near {
                self.near_misses += 1;
                self.nitro = (self.nitro + NEAR_MISS_NITRO).min(1.0);
                self.events.push(Event::new(EventKind::NearMiss, side));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAP_COUNT;

    fn race() -> Race {
        Race::new(Track::coast())
    }

    fn run(r: &mut Race, seconds: f32, input: Input) {
        let dt = 1.0 / 120.0;
        let steps = (seconds / dt) as usize;
        for _ in 0..steps {
            r.step(dt, input);
        }
    }

    /// Closed-loop steering that keeps the car on the centreline (for tests not about steering).
    fn auto_steer(r: &Race, brake: bool) -> f32 {
        let target = (-r.player.d * 0.12).clamp(-0.35, 0.35);
        let steer = ((target - r.heading) * 4.0).clamp(-1.0, 1.0);
        // Stay below the drift threshold when braking so the car brakes instead of drifting.
        if brake { steer.clamp(-0.12, 0.12) } else { steer }
    }

    fn run_auto(r: &mut Race, seconds: f32, mut input: Input) {
        let dt = 1.0 / 120.0;
        let steps = (seconds / dt) as usize;
        for _ in 0..steps {
            input.steer = auto_steer(r, input.brake);
            r.step(dt, input);
        }
    }

    #[test]
    fn countdown_counts_three_two_one_go() {
        let mut r = race();
        let ev = r.drain_events();
        assert_eq!(ev[0].kind, EventKind::Countdown);
        assert_eq!(ev[0].value, 3.0);
        run(&mut r, 1.1, Input::default());
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Countdown && e.value == 2.0));
        run(&mut r, 1.0, Input::default());
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Countdown && e.value == 1.0));
        assert_eq!(r.player.v, 0.0, "car must not move during countdown");
        run(&mut r, 1.0, Input::default());
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Go));
        assert_eq!(r.phase, Phase::Racing);
    }

    #[test]
    fn accelerates_to_base_vmax() {
        let mut r = race();
        r.invuln = 1000.0;
        run_auto(&mut r, 3.05, Input::default());
        run_auto(&mut r, 20.0, Input::default());
        assert!(!r.offroad(), "d={}", r.player.d);
        assert!((r.player.v - BASE_VMAX).abs() < 0.05, "v={}", r.player.v);
        assert!(r.speed_kmh() > 215.0 && r.speed_kmh() < 225.0);
    }

    #[test]
    fn nitro_boosts_and_perfect_is_stronger() {
        let mut r = race();
        r.invuln = 1000.0;
        run_auto(&mut r, 3.05, Input::default());
        run_auto(&mut r, 12.0, Input::default());
        r.nitro = 0.6;
        run_auto(&mut r, 0.1, Input { nitro: true, ..Default::default() });
        assert!(r.nitro_active && !r.nitro_perfect);
        run_auto(&mut r, 1.5, Input::default());
        let normal_v = r.player.v;
        assert!(normal_v > BASE_VMAX + 5.0, "nitro should exceed base vmax: {normal_v}");

        let mut r = race();
        r.invuln = 1000.0;
        run_auto(&mut r, 3.05, Input::default());
        run_auto(&mut r, 12.0, Input::default());
        r.nitro = 0.95;
        run_auto(&mut r, 0.1, Input { nitro: true, ..Default::default() });
        let ev = r.drain_events();
        assert!(r.nitro_perfect);
        assert!(ev.iter().any(|e| e.kind == EventKind::NitroPerfect));
        run_auto(&mut r, 1.5, Input::default());
        assert!(
            r.player.v > normal_v + 1.0,
            "perfect nitro should be stronger: {} vs {}",
            r.player.v,
            normal_v
        );
    }

    #[test]
    fn nitro_denied_below_threshold() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.nitro = 0.1;
        run(&mut r, 0.05, Input { nitro: true, ..Default::default() });
        assert!(!r.nitro_active);
    }

    #[test]
    fn steering_is_manual_and_turns_the_car() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = 300.0;
        r.player.d = 0.0;
        r.player.v = 30.0;
        r.heading = 0.0;
        run(&mut r, 0.25, Input { steer: 1.0, ..Default::default() });
        assert!(r.heading > 0.3, "right steer turns right: heading {}", r.heading);
        assert!(r.player.d > 1.0, "right steer moves right: d {}", r.player.d);

        // Fresh run: left steer turns and moves the car the other way.
        r.steer_cur = 0.0;
        r.player.s = 300.0;
        r.player.d = 0.0;
        r.player.v = 30.0;
        r.heading = 0.0;
        r.player_vd = 0.0;
        run(&mut r, 0.25, Input { steer: -1.0, ..Default::default() });
        assert!(r.heading < -0.3, "left steer turns left: heading {}", r.heading);
        assert!(r.player.d < -1.0, "left steer moves left: d {}", r.player.d);
    }

    #[test]
    fn no_steering_hits_barrier_and_stays_on_asphalt() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        // Put the car just before the sharpest bend of the coast track.
        let len = r.track.length;
        let s_bend = (0..2000)
            .map(|i| i as f32 / 2000.0 * len)
            .max_by(|a, b| {
                let ka = r.track.frame(*a).curvature.abs();
                let kb = r.track.frame(*b).curvature.abs();
                ka.partial_cmp(&kb).unwrap()
            })
            .unwrap()
            - 5.0;
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = s_bend;
        r.player.d = 0.0;
        r.player.v = 60.0;
        r.heading = 0.0;
        // Without steering the car keeps its world heading while the track bends away.
        let p0 = r.track.point(r.player.s, r.player.d);
        for _ in 0..30 {
            r.step(1.0 / 120.0, Input::default());
        }
        let p = r.track.point(r.player.s, r.player.d);
        assert!((p.x - p0.x).hypot(p.z - p0.z) > 5.0, "car must keep moving forward");
        assert!(r.heading > 0.05, "track bent away from the straight car: heading={}", r.heading);
        let mut max_d = 0.0f32;
        let mut min_v = 60.0f32;
        let mut hit_barrier = false;
        for _ in 0..480 {
            r.step(1.0 / 120.0, Input::default());
            let lim = r.lateral_limit();
            assert!(!r.offroad(), "car left the asphalt: d={} lim={lim} h={}", r.player.d, r.heading);
            assert!(r.player.d.abs() <= lim + 1e-4, "d={} lim={lim} h={}", r.player.d, r.heading);
            assert!(r.player.d.abs() <= r.max_d() + 1e-4);
            assert!(r.heading > -0.05, "barrier must not spin the car: h={}", r.heading);
            max_d = max_d.max(r.player.d.abs());
            min_v = min_v.min(r.player.v);
            if r.wall_contact {
                hit_barrier = true;
            }
        }
        assert!(hit_barrier, "car must touch the road-edge barrier");
        assert!(max_d > r.max_d() * 0.95, "car should reach the road edge: max_d={max_d}");
        assert!(min_v < 57.0, "scraping the barrier must slow the car: min_v={min_v}");
    }

    #[test]
    fn road_edge_barrier_aligns_and_slows_without_spin() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = 20.0;
        r.player.d = r.max_d() - 0.5;
        r.player.v = 45.0;
        r.heading = 0.35;
        let mut touched = false;
        let mut min_v = 45.0f32;
        let mut min_heading = 0.35f32;
        for _ in 0..480 {
            r.step(1.0 / 120.0, Input::default());
            let lim = r.lateral_limit();
            assert!(!r.offroad(), "d={} lim={lim} h={}", r.player.d, r.heading);
            assert!(r.player.d.abs() <= lim + 1e-4);
            let (sh, ch) = r.heading.sin_cos();
            let extent = CAR_WHEEL_HALF_W * ch.abs() + CAR_VISUAL_HALF_L * sh.abs();
            assert!(
                r.player.d.abs() + extent <= r.track.half_width - ROAD_EDGE_MARGIN + 1e-3,
                "wheels/body leave the road texture: d={} extent={extent}",
                r.player.d
            );
            if r.wall_contact {
                touched = true;
            }
            min_heading = min_heading.min(r.heading);
            min_v = min_v.min(r.player.v);
        }
        assert!(touched, "steep heading must hit the barrier");
        assert!(min_heading >= -1e-4, "barrier hit must not flip the heading: {min_heading}");
        assert!(r.heading.abs() < 0.05, "car realigns along the barrier: h={}", r.heading);
        assert!(min_v < 40.0, "barrier hit must cost speed: min_v={min_v}");
    }

    #[test]
    fn holding_steer_into_barrier_slides_without_spinning() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = 20.0;
        r.player.d = r.max_d() - 1.0;
        r.player.v = 55.0;
        r.heading = 0.0;
        let steer_in = Input { steer: 0.6, ..Default::default() };
        let mut touched = false;
        for _ in 0..(2.0 / (1.0 / 120.0)) as usize {
            r.step(1.0 / 120.0, steer_in);
            assert!(r.heading > -0.05 && r.heading < 1.2, "h={}", r.heading);
            assert!(!r.offroad());
            assert!(r.player.d.abs() <= r.lateral_limit() + 1e-4);
            if r.wall_contact {
                touched = true;
            }
        }
        assert!(touched, "steering into the wall must reach the barrier");
        assert!(r.player.v > 5.0, "car keeps sliding forward: v={}", r.player.v);
    }

    #[test]
    fn collision_knock_stays_on_asphalt_without_turning() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.ai[1].s = 600.0;
        r.ai[2].s = 700.0;
        r.player.s = 300.0;
        r.player.d = 4.8;
        r.player.v = 60.0;
        r.heading = 0.0;
        r.player_vd = 0.0;
        r.damage = 0.0;
        r.invuln = 0.0;
        r.hit_cd = 0.0;
        r.ai[0].s = 300.0;
        r.ai[0].d = 3.8; // rival on the left knocks the player to the right
        r.step(1.0 / 120.0, Input::default());
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Crash), "collision must register");
        assert!(r.player_vd > 5.0, "outward slide impulse: {}", r.player_vd);
        assert!(r.heading.abs() < 0.01, "impact must not turn the car: heading={}", r.heading);
        let mut max_d = r.player.d;
        for _ in 0..240 {
            r.step(1.0 / 120.0, Input::default());
            let lim = r.lateral_limit();
            assert!(!r.offroad(), "knocked car left the road: d={} lim={lim}", r.player.d);
            assert!(r.player.d.abs() <= lim + 1e-4);
            max_d = max_d.max(r.player.d.abs());
        }
        assert!(max_d > r.max_d() * 0.95, "knock should push the car to the barrier: max_d={max_d}");
        assert!(r.player.d < max_d, "guardrail bounces the car back inward: d={}", r.player.d);
    }

    #[test]
    fn wrong_way_shows_and_auto_recovers_after_ten_seconds() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.invuln = 1000.0;
        r.player.s = 400.0;
        r.player.d = 2.0;
        r.player.v = 30.0;
        r.heading = std::f32::consts::PI;
        r.damage = 35.0;
        r.step(1.0 / 120.0, Input::default());
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::WrongWay), "events: {ev:?}");
        assert!(r.wrong_way);
        assert!(r.wrong_way_remaining() > 9.9 && r.wrong_way_remaining() <= WRONG_WAY_TIMEOUT);
        let s0 = r.player.s;
        run(&mut r, 1.0, Input::default());
        assert!(r.player.s < s0, "car drives backwards along the track: {} -> {}", s0, r.player.s);
        assert!(r.wrong_way, "still wrong way after 1s");
        assert!(!r.drain_events().iter().any(|e| e.kind == EventKind::Respawn));
        run(&mut r, WRONG_WAY_TIMEOUT - 1.15, Input::default());
        assert!(r.wrong_way, "wrong way just before timeout: {} s", r.wrong_way_time);
        assert!(!r.drain_events().iter().any(|e| e.kind == EventKind::Respawn));
        let mut respawn_value = None;
        for _ in 0..60 {
            r.step(1.0 / 120.0, Input::default());
            if let Some(e) = r.drain_events().into_iter().find(|e| e.kind == EventKind::Respawn) {
                respawn_value = Some(e.value);
                break;
            }
        }
        let respawn_value = respawn_value.expect("auto recovery event after 10 s");
        assert!((respawn_value - 1.0).abs() < 1e-4, "wrong-way respawn marker: {respawn_value}");
        assert_eq!(r.player.d, 0.0);
        assert_eq!(r.heading, 0.0);
        assert_eq!(r.player_vd, 0.0);
        assert_eq!(r.player.v, 20.0);
        assert!(!r.wrong_way);
        assert_eq!(r.wrong_way_remaining(), 0.0);
        assert_eq!(r.damage, 35.0, "wrong-way recovery does not repair the car");
        assert!(r.invuln > 0.0);
        assert!(!r.offroad());
        // Car now drives forward along the track.
        let s_after = r.player.s;
        run(&mut r, 1.0, Input::default());
        assert!(r.player.s > s_after);
    }

    #[test]
    fn wrong_way_timer_resets_when_back_on_route() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.invuln = 1000.0;
        r.player.s = 400.0;
        r.player.d = 0.0;
        r.player.v = 30.0;
        r.heading = std::f32::consts::PI;
        run(&mut r, 3.0, Input::default());
        assert!(r.wrong_way && r.wrong_way_time > 2.9);
        r.heading = 0.0;
        r.player.d = 0.0;
        r.step(1.0 / 120.0, Input::default());
        assert!(!r.wrong_way && r.wrong_way_time == 0.0, "timer resets when driving forward");
        run_auto(&mut r, 8.0, Input::default());
        assert!(!r.drain_events().iter().any(|e| e.kind == EventKind::Respawn));
        assert!(r.player.d.abs() <= r.lateral_limit() + 1e-4);
    }

    #[test]
    fn all_maps_keep_player_and_rivals_on_asphalt() {
        for id in 0..MAP_COUNT {
            let mut r = Race::new(Track::map(id));
            r.invuln = 1000.0;
            run_auto(&mut r, 3.05, Input::default());
            let max_d = r.max_d();
            for a in &r.ai {
                assert!(a.d.abs() <= max_d + 1e-4, "map {id}: rival off road d={}", a.d);
            }
            for step in 0..(10.0 / (1.0 / 120.0)) as usize {
                let steer = auto_steer(&r, false);
                r.step(1.0 / 120.0, Input { steer, ..Default::default() });
                let lim = r.lateral_limit();
                assert!(!r.offroad(), "map {id} step {step}: d={} lim={lim}", r.player.d);
                assert!(
                    r.player.d.abs() <= lim + 1e-4,
                    "map {id} step {step}: d={} lim={lim} h={}",
                    r.player.d,
                    r.heading
                );
                for a in &r.ai {
                    assert!(a.d.abs() <= max_d + 1e-4, "map {id}: rival d={} max_d={max_d}", a.d);
                }
            }
        }
    }

    #[test]
    fn respawn_returns_car_to_track_center_and_heading() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.player.s = 400.0;
        r.player.d = 9.0;
        r.player.v = 30.0;
        r.heading = 0.6;
        r.player_vd = 4.0;
        r.damage = 95.0;
        r.invuln = 0.0;
        r.hit_cd = 0.0;
        r.ai[1].s = 900.0;
        r.ai[2].s = 1000.0;
        r.ai[0].s = r.player.s;
        r.ai[0].d = r.player.d - 0.2;
        r.step(1.0 / 120.0, Input::default());
        assert!(r.wreck_timer > 0.0, "damage above 100% wrecks");
        let mut respawned = false;
        for _ in 0..(2.0 / (1.0 / 120.0)) as usize {
            r.step(1.0 / 120.0, Input::default());
            if r.drain_events().iter().any(|e| e.kind == EventKind::Respawn) {
                respawned = true;
                break;
            }
        }
        assert!(respawned, "respawn event after crash lock");
        assert_eq!(r.player.d, 0.0);
        assert_eq!(r.heading, 0.0);
        assert_eq!(r.player_vd, 0.0);
        assert_eq!(r.damage, 0.0);
        assert!(!r.offroad());
    }

    #[test]
    fn collects_a_coin() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        let coin = r.coins[0];
        r.player.s = coin.s - 4.0;
        r.player.d = coin.d;
        r.player_vd = 0.0;
        let before = r.nitro;
        let mut got = false;
        for _ in 0..(1.0 / (1.0 / 120.0)) as usize {
            r.step(1.0 / 120.0, Input::default());
            if r.drain_events().iter().any(|e| e.kind == EventKind::Coin) {
                got = true;
                break;
            }
        }
        assert!(got);
        assert_eq!(r.coins_taken, 1);
        assert!(r.nitro >= before + COIN_NITRO - 1e-4 || r.nitro == 1.0);
    }

    #[test]
    fn drift_tap_enters_charges_and_exits() {
        let mut r = race();
        r.invuln = 1000.0;
        r.nitro = 0.0;
        run(&mut r, 3.05, Input::default());
        r.player.v = 45.0;
        r.player.s = 300.0;
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.heading = 0.0;
        r.player.d = 0.0;
        // Tap brake while steering at speed enters a drift; the brake must be released.
        r.step(1.0 / 120.0, Input { steer: 0.4, brake: true, ..Default::default() });
        assert!(r.drift, "brake tap while steering enters drift");
        let before = r.nitro;
        // Keep steering (no brake held): drift persists while charging nitro.
        for i in 0..(0.5 / (1.0 / 120.0)) as usize {
            let steer = if r.heading > 0.0 { -0.25 } else { 0.25 };
            r.step(1.0 / 120.0, Input { steer, ..Default::default() });
            assert!(r.drift, "drift persists while steering (step {i}, h={})", r.heading);
        }
        assert!(r.nitro > before + 0.02, "drift charges nitro: {} -> {}", before, r.nitro);
        // Second brake tap exits drift.
        r.step(1.0 / 120.0, Input { steer: 0.4, brake: true, ..Default::default() });
        assert!(!r.drift, "second brake tap exits drift");
        // Re-enter, then straighten the wheel for longer than the exit delay.
        r.player.v = 45.0;
        r.heading = 0.0;
        r.step(1.0 / 120.0, Input { steer: 0.4, ..Default::default() });
        r.step(1.0 / 120.0, Input { steer: 0.4, brake: true, ..Default::default() });
        assert!(r.drift, "re-entered drift");
        r.step(1.0 / 120.0, Input { steer: 0.0, ..Default::default() });
        run(&mut r, DRIFT_EXIT_DELAY + 0.05, Input::default());
        assert!(!r.drift, "straightening the wheel exits drift after delay");
    }

    #[test]
    fn drift_tap_ignored_below_speed_or_without_steer() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = 300.0;
        r.player.v = 10.0;
        r.step(1.0 / 120.0, Input { steer: 0.6, brake: true, ..Default::default() });
        assert!(!r.drift, "drift needs speed");
        r.player.v = 45.0;
        r.brake_prev = false;
        r.step(1.0 / 120.0, Input { steer: 0.0, brake: true, ..Default::default() });
        assert!(!r.drift, "drift needs steering");
    }

    #[test]
    fn perfect_nitro_on_stack_and_high_speed_taper() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.nitro = 0.5;
        run(&mut r, 0.02, Input { nitro: true, ..Default::default() });
        assert!(r.nitro_active && !r.nitro_perfect);
        run(&mut r, 0.05, Input::default());
        r.nitro = 0.8;
        r.drain_events();
        run(&mut r, 0.02, Input { nitro: true, ..Default::default() });
        let ev = r.drain_events();
        assert_eq!(r.nitro_stage, 2);
        assert!(r.nitro_perfect, "stack press in sweet spot upgrades to perfect nitro");
        assert!(ev.iter().any(|e| e.kind == EventKind::NitroPerfect), "events: {ev:?}");

        // Steering authority tapers near top speed (curvature baseline subtracted).
        let yaw_gain = |v: f32, steer: f32| {
            let mut s = race();
            s.invuln = 1000.0;
            run(&mut s, 3.05, Input::default());
            s.ai.iter_mut().for_each(|a| a.s = 900.0);
            s.player.s = 300.0;
            s.player.d = 0.0;
            s.player.v = v;
            s.heading = 0.0;
            s.step(1.0 / 120.0, Input { steer, ..Default::default() });
            for _ in 0..20 {
                s.player.v = v;
                s.step(1.0 / 120.0, Input { steer, ..Default::default() });
            }
            s.heading
        };
        let mid = yaw_gain(30.0, 1.0) - yaw_gain(30.0, 0.0);
        let top = yaw_gain(80.0, 1.0) - yaw_gain(80.0, 0.0);
        assert!(mid > 0.1, "mid-speed steering: {mid}");
        assert!(top < mid * 0.85, "top-speed steering must taper: top={top} mid={mid}");
    }

    #[test]
    fn hard_wall_hit_cancels_nitro() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = 300.0;
        r.player.d = r.max_d() - 2.0;
        r.player.v = 80.0;
        r.heading = 0.2;
        r.nitro = 0.5;
        r.step(1.0 / 120.0, Input { nitro: true, ..Default::default() });
        assert!(r.nitro_active);
        r.drain_events();
        let mut ended = false;
        for _ in 0..240 {
            r.player.v = r.player.v.max(75.0);
            r.step(1.0 / 120.0, Input { steer: 0.4, ..Default::default() });
            if r.drain_events().iter().any(|e| e.kind == EventKind::NitroEnd) {
                ended = true;
                break;
            }
        }
        assert!(ended, "hard barrier hit must end nitro");
        assert!(!r.nitro_active && !r.nitro_perfect && r.nitro_stage == 0);
        assert!(!r.offroad());
    }

    #[test]
    fn brake_slows_to_stop_reverses_and_release_reaccelerates() {
        let mut r = race();
        r.invuln = 1000.0;
        run_auto(&mut r, 3.05, Input::default());
        run_auto(&mut r, 14.0, Input::default());
        let fast = r.player.v;
        assert!(fast > 55.0, "v={fast}");
        run_auto(&mut r, 1.0, Input { brake: true, ..Default::default() });
        assert!(r.player.v < fast - 20.0, "brake must slow: {} -> {}", fast, r.player.v);
        run_auto(&mut r, 1.05, Input { brake: true, ..Default::default() });
        assert!(r.player.v.abs() < 1.0, "brake must stop the car: v={}", r.player.v);
        run_auto(&mut r, 1.0, Input { brake: true, ..Default::default() });
        assert!(r.player.v < -1.0, "holding brake at standstill reverses: v={}", r.player.v);
        assert!(r.player.v >= -REVERSE_VMAX - 1e-3, "reverse speed is capped: v={}", r.player.v);
        run_auto(&mut r, 2.0, Input::default());
        assert!(r.player.v > 15.0, "release must accelerate forward again: v={}", r.player.v);
    }

    #[test]
    fn reversing_triggers_wrong_way_and_auto_returns_to_track() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.ai.iter_mut().for_each(|a| a.s = 900.0);
        r.player.s = 400.0;
        r.player.d = 0.0;
        r.player.v = 0.0;
        r.heading = 0.0;
        r.damage = 20.0;
        r.drain_events();
        let brake = Input { brake: true, ..Default::default() };
        run(&mut r, 0.4, brake);
        assert!(r.player.v.abs() < 0.01, "brake holds the car still before reverse delay: v={}", r.player.v);
        assert!(!r.wrong_way, "no wrong-way before reverse engages");
        run(&mut r, 0.8, brake);
        assert!(r.player.v < -2.0, "reverse speed: v={}", r.player.v);
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::WrongWay), "events: {ev:?}");
        assert!(r.wrong_way);
        let s0 = r.player.s;
        assert!(s0 < 400.0, "car backs up along the track: s={s0}");
        // Reverse steering flips: steer right while backing turns the nose left.
        run(&mut r, 0.3, Input { brake: true, steer: 1.0, ..Default::default() });
        assert!(r.heading < 0.0, "reverse steer right turns nose left: heading={}", r.heading);
        assert!(!r.offroad());
        assert!(r.player.d.abs() <= r.lateral_limit() + 1e-4);
        // Back on the road with brake held and steering corrections: timer runs and returns the car.
        let dt = 1.0 / 120.0;
        let reverse_auto = |r: &mut Race, seconds: f32| {
            let steps = (seconds / dt) as usize;
            for _ in 0..steps {
                // Reversing flips steering: nose heading must lean toward the centre.
                let steer = ((r.heading - r.player.d * 0.12) * 4.0).clamp(-0.35, 0.35);
                r.step(dt, Input { brake: true, steer, ..Default::default() });
            }
        };
        r.heading = 0.0;
        r.player.d = 0.0;
        r.steer_cur = 0.0;
        r.player_vd = 0.0;
        r.drain_events();
        let remaining = WRONG_WAY_TIMEOUT - r.wrong_way_time;
        reverse_auto(&mut r, remaining - 0.05);
        assert!(r.wrong_way, "still reversing before timeout: {}", r.wrong_way_time);
        assert!(r.drain_events().iter().all(|e| e.kind != EventKind::Respawn));
        let mut respawn_value = None;
        for _ in 0..60 {
            r.step(1.0 / 120.0, brake);
            if let Some(e) = r.drain_events().into_iter().find(|e| e.kind == EventKind::Respawn) {
                respawn_value = Some(e.value);
                break;
            }
        }
        let respawn_value = respawn_value.expect("auto return after reversing for 10 s");
        assert!((respawn_value - 1.0).abs() < 1e-4);
        assert!((r.player.v - 20.0).abs() < 0.01, "returned moving forward: v={}", r.player.v);
        assert_eq!(r.heading, 0.0);
        assert!(!r.wrong_way);
        assert!(!r.offroad());
        // Holding brake after the return stops then backs up again; release drives forward.
        run(&mut r, 0.5, Input::default());
        assert!(r.player.v > 20.0, "car drives forward after recovery: v={}", r.player.v);
    }

    #[test]
    fn nitro_stages_stack_to_max() {
        let mut r = race();
        r.invuln = 1000.0;
        run(&mut r, 3.05, Input::default());
        r.nitro = 0.6;
        run(&mut r, 0.02, Input { nitro: true, ..Default::default() });
        assert_eq!(r.nitro_stage, 1);
        assert!(!r.nitro_perfect);
        run(&mut r, 0.05, Input::default());
        r.nitro = 0.6;
        run(&mut r, 0.02, Input { nitro: true, ..Default::default() });
        assert_eq!(r.nitro_stage, 2, "second press stacks nitro");
        run(&mut r, 0.05, Input::default());
        r.nitro = 0.6;
        run(&mut r, 0.02, Input { nitro: true, ..Default::default() });
        assert_eq!(r.nitro_stage, 3, "third press reaches max nitro");
        run(&mut r, 0.05, Input::default());
        r.nitro = 0.6;
        run(&mut r, 0.02, Input { nitro: true, ..Default::default() });
        assert_eq!(r.nitro_stage, 3, "stage four does not exist");
        assert!(r.nitro >= NITRO_MIN_STAGE, "denied press must not drain nitro");
        r.player.v = 90.0;
        run(&mut r, 0.2, Input::default());
        assert!(r.nitro_active && r.player.v >= 90.0, "stage 3 top speed: {}", r.player.v);
    }

    #[test]
    fn nitro_knocks_down_rival_without_wreck() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        let target_s = r.ai[0].s;
        let target_d = r.ai[0].d;
        r.ai[1].s = target_s + 500.0;
        r.ai[2].s = target_s + 500.0;
        r.player.s = target_s - 30.0;
        r.player.d = target_d;
        r.player.v = 70.0;
        r.invuln = 0.0;
        r.nitro = 0.5;
        r.step(1.0 / 120.0, Input { nitro: true, ..Default::default() });
        assert!(r.nitro_active);
        let mut done = false;
        for _ in 0..(1.0 / (1.0 / 120.0)) as usize {
            r.step(1.0 / 120.0, Input::default());
            for e in r.drain_events() {
                assert_ne!(e.kind, EventKind::Crash, "nitro collision must not wreck the player");
                if e.kind == EventKind::Takedown {
                    done = true;
                }
            }
            if done {
                break;
            }
        }
        assert!(done, "rival should be knocked down");
        assert_eq!(r.knockdowns, 1);
        assert!(r.ai[0].stun > 0.0 && r.ai[0].v < 20.0, "stun={} v={}", r.ai[0].stun, r.ai[0].v);
        assert!(r.wreck_timer <= 0.0);
    }

    #[test]
    fn collision_damage_scales_with_speed() {
        assert!((collision_damage(0.0) - 5.0).abs() < 1e-4);
        assert!((collision_damage(150.0) - 10.0).abs() < 1e-4);
        assert!((collision_damage(300.0) - 15.0).abs() < 1e-4);
        assert!((collision_damage(999.0) - 15.0).abs() < 1e-4);
    }

    fn hit_rival_once(r: &mut Race, speed: f32) -> Vec<Event> {
        run(r, 3.05, Input::default());
        r.ai[1].s = 500.0;
        r.ai[2].s = 600.0;
        r.player.s = r.ai[0].s;
        r.player.d = r.ai[0].d;
        r.player.v = speed;
        r.invuln = 0.0;
        r.hit_cd = 0.0;
        r.step(1.0 / 120.0, Input { brake: true, ..Default::default() });
        r.drain_events()
    }

    #[test]
    fn collision_damage_depends_on_speed_in_race() {
        let mut slow = race();
        slow.damage = 0.0;
        let ev_slow = hit_rival_once(&mut slow, 5.0);
        let dmg_slow = ev_slow.iter().find(|e| e.kind == EventKind::Crash).expect("crash event").value;

        let mut fast = race();
        fast.damage = 0.0;
        let ev_fast = hit_rival_once(&mut fast, 80.0);
        let dmg_fast = ev_fast.iter().find(|e| e.kind == EventKind::Crash).expect("crash event").value;

        assert!((5.0..=6.5).contains(&dmg_slow), "slow impact dmg={dmg_slow}");
        assert!((13.5..=15.0).contains(&dmg_fast), "fast impact dmg={dmg_fast}");
        assert!(dmg_fast > dmg_slow);
        assert_eq!(slow.wreck_timer, 0.0, "one hit must not wreck");
        assert_eq!(slow.damage, dmg_slow);
        assert!(slow.hit_cd > 0.0);
    }

    #[test]
    fn collision_accumulates_and_wrecks_only_above_100() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.ai[1].s = 500.0;
        r.ai[2].s = 600.0;
        r.invuln = 0.0;
        r.player.v = 0.0;
        r.damage = 0.0;
        let brake = Input { brake: true, ..Default::default() };
        // 20 collisions at standstill = 5% each = exactly 100%: still no wreck.
        for n in 1..=20 {
            r.hit_cd = 0.0;
            r.player.s = r.ai[0].s;
            r.player.d = r.ai[0].d;
            r.step(1.0 / 120.0, brake);
            let ev = r.drain_events();
            assert!(ev.iter().any(|e| e.kind == EventKind::Crash), "hit {n} must emit Crash");
            assert!((r.damage - n as f32 * 5.0).abs() < 1e-3, "hit {n}: damage={}", r.damage);
            assert_eq!(r.wreck_timer, 0.0, "hit {n} at {}% must not wreck", r.damage);
        }
        assert!((r.damage - 100.0).abs() < 1e-3);
        // Overlap without cooldown ending must not deal damage every frame.
        r.player.s = r.ai[0].s;
        r.player.d = r.ai[0].d;
        r.step(1.0 / 120.0, brake);
        r.drain_events();
        assert!((r.damage - 100.0).abs() < 1e-3, "cooldown must block repeated damage");
        // 21st counted collision pushes damage above 100% -> wreck.
        r.hit_cd = 0.0;
        r.player.s = r.ai[0].s;
        r.player.d = r.ai[0].d;
        r.step(1.0 / 120.0, brake);
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Crash));
        assert!(r.wreck_timer > 0.0, "damage above 100% must wreck");
        assert_eq!(r.damage, DAMAGE_WRECK_PCT);
        // Automatic respawn after CRASH_LOCK restores the car.
        run(&mut r, CRASH_LOCK + 0.05, brake);
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Respawn), "events: {:?}", ev);
        assert_eq!(r.wreck_timer, 0.0);
        assert_eq!(r.damage, 0.0, "respawn restores damage");
        assert!(r.player.v > 0.0);
        assert!(r.invuln > 0.0);
    }

    #[test]
    fn auto_repair_heals_with_interval() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.invuln = 1000.0;
        r.damage = 12.0;
        r.repair_timer = 0.0;
        run_auto(&mut r, DAMAGE_REPAIR_INTERVAL - 0.1, Input::default());
        assert!((r.damage - 12.0).abs() < 1e-4, "no repair before interval: {}", r.damage);
        run_auto(&mut r, 0.2, Input::default());
        assert!((r.damage - 7.0).abs() < 1e-3, "first repair step: {}", r.damage);
        run_auto(&mut r, DAMAGE_REPAIR_INTERVAL, Input::default());
        assert!((r.damage - 2.0).abs() < 1e-3, "second repair step: {}", r.damage);
        run_auto(&mut r, DAMAGE_REPAIR_INTERVAL, Input::default());
        assert_eq!(r.damage, 0.0, "repair clamps at zero");
        // A counted collision resets the repair countdown.
        r.invuln = 0.0;
        r.damage = 20.0;
        r.repair_timer = 1.9;
        r.hit_cd = 0.0;
        r.player.v = 10.0;
        r.player.s = r.ai[0].s;
        r.player.d = r.ai[0].d;
        r.step(1.0 / 120.0, Input { brake: true, ..Default::default() });
        r.drain_events();
        assert_eq!(r.repair_timer, 0.0);
        assert!(r.damage > 20.0, "collision adds damage: {}", r.damage);
    }

    #[test]
    fn near_miss_gives_nitro() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        let ai = r.ai[0].clone();
        // player just behind and alongside, will pass this step
        r.player.s = ai.s - 0.3;
        r.player.d = ai.d + 2.4;
        r.player.v = 80.0;
        r.player_vd = 0.0;
        r.invuln = 5.0;
        let before = r.nitro;
        r.step(1.0 / 120.0, Input::default());
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::NearMiss), "events: {:?}", ev);
        assert_eq!(r.near_misses, 1);
        assert!(r.nitro >= before + NEAR_MISS_NITRO - 1e-4 || r.nitro == 1.0);
    }

    #[test]
    fn race_finishes_with_place() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.player.s = r.track.length - 5.0;
        r.player.v = 60.0;
        run(&mut r, 1.0, Input::default());
        assert_eq!(r.phase, Phase::Finished);
        assert!(r.finish_time > 0.0);
        assert!((1..=4).contains(&r.finish_place));
        assert_eq!(r.finish_place, 1, "player thrown to the very end leads the pack");
        let ev = r.drain_events();
        assert!(ev.iter().any(|e| e.kind == EventKind::Finish));
        // coasting: no panic and no further finish events
        run(&mut r, 2.0, Input::default());
        assert!(!r.drain_events().iter().any(|e| e.kind == EventKind::Finish));
    }

    #[test]
    fn ai_races_forward() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        let before: Vec<f32> = r.ai.iter().map(|a| a.s).collect();
        run(&mut r, 5.0, Input::default());
        for (i, a) in r.ai.iter().enumerate() {
            assert!(a.s > before[i] + 80.0, "ai {} moved {} m", i, a.s - before[i]);
            assert!(a.v > 40.0);
            assert!(a.d.abs() <= r.max_d() + 1e-4);
        }
    }
    #[test]
    fn scrape_event_and_run_stats_are_tracked() {
        let mut r = Race::new(Track::coast());
        let dt = 1.0 / 120.0;
        // Countdown + accelerate straight with closed-loop steering.
        for _ in 0..(12.0 / dt) as usize {
            let steer = auto_steer(&r, false);
            r.step(dt, Input { steer, nitro: false, brake: false });
        }
        let _ = r.drain_events();
        let mut scraped = false;
        for _ in 0..(2.5 / dt) as usize {
            r.step(dt, Input { steer: 0.8, nitro: false, brake: false });
            if r.drain_events().iter().any(|e| e.kind == EventKind::Scrape) {
                scraped = true;
                break;
            }
        }
        assert!(scraped, "hard wall contact must emit Scrape");
        assert!(r.drift_total == 0.0 && r.perfect_nitros == 0);
        // Enter a drift and hold it: totals must grow.
        let mut r = Race::new(Track::coast());
        for _ in 0..(9.0 / dt) as usize {
            let steer = auto_steer(&r, false);
            r.step(dt, Input { steer, nitro: false, brake: false });
        }
        r.step(dt, Input { steer: 0.5, nitro: false, brake: true });
        for _ in 0..(1.2 / dt) as usize {
            let steer = auto_steer(&r, false).signum() * 0.5;
            r.step(dt, Input { steer, nitro: false, brake: false });
        }
        assert!(r.drift_total > 0.8, "drift_total {}", r.drift_total);
        assert!(r.drift_best > 0.8, "drift_best {}", r.drift_best);
    }

    #[test]
    fn finish_now_ends_race_with_current_place() {
        let mut r = race();
        run_auto(&mut r, 3.05, Input::default());
        assert_eq!(r.phase, Phase::Racing);
        r.finish_now();
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.finish_place, r.place());
        assert!(r.drain_events().iter().any(|e| e.kind == EventKind::Finish));
        // second call is a no-op
        let t = r.finish_time;
        r.finish_now();
        assert_eq!(r.finish_time, t);
    }

    #[test]
    fn elimination_removes_trailing_rival_and_ends_on_win_or_ko() {
        let mut r = race();
        run_auto(&mut r, 3.05, Input::default());
        r.ai[0].s = 500.0;
        r.ai[1].s = 520.0;
        r.ai[2].s = 540.0;
        r.player.s = 600.0;
        assert_eq!(r.elimination_tick(), 0);
        assert_eq!(r.ai.len(), 2);
        assert_eq!(r.eliminated_ai, 1);
        assert!(r.ai.iter().all(|a| a.s > 500.0), "slowest rival removed");
        assert_eq!(r.elimination_tick(), 0);
        let ev = r.drain_events();
        assert!(!ev.iter().any(|e| e.kind == EventKind::Finish));
        assert_eq!(r.elimination_tick(), 2, "last rival removed ends the race");
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.finish_place, 1);
        assert_eq!(r.eliminated_ai, 3);
        assert!(r.drain_events().iter().any(|e| e.kind == EventKind::Finish));

        // Player behind every rival is knocked out.
        let mut r2 = race();
        run_auto(&mut r2, 3.05, Input::default());
        r2.player.s = 400.0;
        r2.ai[0].s = 450.0;
        r2.ai[1].s = 470.0;
        r2.ai[2].s = 490.0;
        assert_eq!(r2.elimination_tick(), 1);
        assert!(r2.player_out);
        assert_eq!(r2.phase, Phase::Finished);
        assert_eq!(r2.finish_place, 4);
        assert_eq!(r2.ai.len(), 3);
    }

    #[test]
    fn multi_lap_race_advances_lap_and_finishes_on_last() {
        let mut r = Race::with_tuning_laps(Track::coast(), CarTuning::default(), 2);
        run(&mut r, 3.05, Input::default());
        assert_eq!(r.lap, 1);
        let len = r.track.length;
        r.player.s = len - 4.0;
        r.player.v = 30.0;
        r.player.d = 0.0;
        r.heading = 0.0;
        run(&mut r, 0.4, Input::default());
        let ev = r.drain_events();
        assert_eq!(r.lap, 2);
        assert_eq!(r.phase, Phase::Racing);
        assert!(ev.iter().any(|e| e.kind == EventKind::Lap && e.value == 2.0), "events: {:?}", ev);
        assert!(r.progress() > 0.45 && r.progress() < 0.55, "progress={}", r.progress());
        r.player.s = len * 2.0 - 4.0;
        r.player.v = 30.0;
        r.player.d = 0.0;
        r.heading = 0.0;
        run(&mut r, 0.4, Input::default());
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.finish_place, 1);
        assert!(r.progress() >= 0.999);
    }

    #[test]
    fn difficulty_scales_ai_pace() {
        let run_for = |d: Difficulty| {
            let mut r = Race::with_options(Track::coast(), CarTuning::default(), 1, d);
            run(&mut r, 3.05 + 8.0, Input::default());
            r.ai[0].s
        };
        let easy = run_for(Difficulty::Easy);
        let normal = run_for(Difficulty::Normal);
        let extreme = run_for(Difficulty::Extreme);
        assert!(easy < normal - 15.0, "easy={easy} normal={normal}");
        assert!(extreme > normal + 10.0, "extreme={extreme} normal={normal}");
        assert_eq!(Difficulty::from_u32(0), Difficulty::Easy);
        assert_eq!(Difficulty::from_u32(2), Difficulty::Hard);
        assert_eq!(Difficulty::from_u32(3), Difficulty::Extreme);
        assert_eq!(Difficulty::from_u32(1), Difficulty::Normal);
    }

    #[test]
    fn player_smashes_obstacle_for_nitro() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        r.player.s = 10.0;
        r.player.d = 0.0;
        r.player.v = 40.0;
        r.heading = 0.0;
        r.nitro = 0.3;
        r.obstacles = vec![Obstacle { s: 20.0, d: 0.0, kind: 1, broken: false }];
        let mut smashed = false;
        for _ in 0..120 {
            r.step(1.0 / 120.0, Input::default());
            if r.drain_events().iter().any(|e| e.kind == EventKind::Smash) {
                smashed = true;
                break;
            }
        }
        assert!(smashed, "obstacle must smash on impact");
        assert_eq!(r.smashes, 1);
        assert!(r.obstacles[0].broken);
        assert!(r.nitro > 0.3, "smash adds nitro: {}", r.nitro);
        assert!(r.player.v > 20.0);
    }

    #[test]
    fn second_hit_on_stunned_rival_is_knockout() {
        let mut r = race();
        run(&mut r, 3.05, Input::default());
        let target_s = r.ai[0].s + 60.0;
        let target_d = r.ai[0].d;
        r.ai[0].s = target_s;
        r.ai[0].d = target_d;
        r.ai[0].v = 0.0;
        r.ai[0].stun = 1.0;
        r.ai[0].wreck = 0.0;
        r.ai[1].s = 900.0;
        r.ai[2].s = 950.0;
        r.player.s = target_s - 10.0;
        r.player.d = target_d;
        r.player.v = 45.0;
        r.heading = 0.0;
        r.invuln = 0.0;
        r.hit_cd = 0.0;
        let mut ko = false;
        for _ in 0..240 {
            r.step(1.0 / 120.0, Input::default());
            if r.drain_events().iter().any(|e| e.kind == EventKind::Knockout) {
                ko = true;
                break;
            }
        }
        assert!(ko, "second hit must emit Knockout");
        assert_eq!(r.knockouts, 1);
        assert!(r.ai[0].wreck > 0.0 && r.ai[0].stun > TAKEDOWN_STUN);
        assert_eq!(r.wreck_timer, 0.0, "knockout does not wreck the player");
    }

    #[test]
    fn extreme_rivals_use_nitro_and_ram() {
        let mut r = Race::with_options(Track::coast(), CarTuning::default(), 1, Difficulty::Extreme);
        run(&mut r, 3.05, Input::default());
        let ai_s = 200.0;
        r.ai[0].s = ai_s;
        r.ai[0].d = 0.0;
        r.ai[0].target_d = 0.0;
        r.ai[0].v = 55.0;
        r.ai[1].s = 800.0;
        r.ai[2].s = 900.0;
        r.player.s = ai_s + 10.0;
        r.player.d = 0.0;
        r.player.v = 12.0;
        r.invuln = 0.0;
        r.hit_cd = 0.0;
        r.obstacles.clear();
        let mut rammed = false;
        let mut boosted = false;
        for _ in 0..360 {
            r.step(1.0 / 120.0, Input::default());
            if r.ai[0].nitro_t > 0.0 || r.ai[0].v > 62.0 {
                boosted = true;
            }
            if r.drain_events().iter().any(|e| e.kind == EventKind::Crash) {
                rammed = true;
                break;
            }
        }
        assert!(rammed, "extreme rival should ram a slow player");
        assert!(r.damage > 0.0 || r.wreck_timer > 0.0);
        // Extreme bots eventually charge nitro on straights.
        r.player.s = ai_s + 400.0;
        r.player.v = 60.0;
        for _ in 0..1200 {
            r.step(1.0 / 120.0, Input::default());
            if r.ai[0].nitro_t > 0.0 || r.ai[1].nitro_t > 0.0 {
                boosted = true;
                break;
            }
        }
        assert!(boosted, "extreme bots should fire nitro");
    }

}
