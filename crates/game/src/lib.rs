//! Game orchestration for ВИРАЖ 3D: scenes, camera, dynamic geometry, HUD.

mod fx;
use fx::Fx;
use glam::{Mat4, Vec3};
use virazh_render::mesh::{self, Mesh, ROAD_SURFACE_LIFT};
use virazh_core::{SceneManager, Settings};
use virazh_plugins::{FrameInfo, PluginHost};
use virazh_render::{basis_matrix, rotated_basis, Camera, CarRender, Renderer, Sprite};
use virazh_sim::{CarTuning, Difficulty, EventKind, Input, Phase, Race, Track, BASE_VMAX};

const STEP: f32 = 1.0 / 120.0;
const TAU: f32 = std::f32::consts::TAU;

pub const CAR_COLORS: [[f32; 4]; 4] = [
    [1.0, 0.46, 0.10, 1.0],  // player: sunset orange
    [0.10, 0.76, 1.0, 1.0],  // cyan
    [1.0, 0.22, 0.70, 1.0],  // magenta
    [0.56, 0.95, 0.24, 1.0], // lime
];

pub struct Game {
    pub renderer: Renderer,
    pub track: Track,
    pub screens: SceneManager,
    race: Option<Race>,
    input: Input,
    acc: f32,
    time: f32,
    attract_t: f32,
    cam: Camera,
    cam_ready: bool,
    /// Camera offsets relative to the car, smoothed separately (feed-forward rig).
    cam_eye_rel: Vec3,
    cam_look_rel: Vec3,
    shake: f32,
    events: Vec<(&'static str, f32)>,
    dyn_mesh: Mesh,
    car_tpl: Mesh,
    coin_tpl: Mesh,
    flame_tpl: Mesh,
    last_d: [f32; 4],
    last_ok: [bool; 4],
    lineup: [u32; 4],
    tuning: CarTuning,
    /// Lap count applied to the next started race (1..=99).
    laps: u32,
    difficulty: Difficulty,
    obstacle_tpl: [Mesh; 3],
    paints: [[f32; 4]; 64],
    rims: [[f32; 4]; 64],
    showroom: bool,
    showroom_id: u32,
    showroom_t: f32,
    studio_active: bool,
    world: Mesh,
    podium_tpl: Mesh,
    spin: [f32; 4],
    car_draws: Vec<CarRender>,
    fx: Fx,
    sprites: Vec<Sprite>,
    bursts: Vec<(EventKind, f32)>,
    plugins: PluginHost,
    /// Brief simulation freeze for impact feel (seconds).
    hitstop: f32,
    /// Best-lap / challenge ghost samples: [t, s, d, heading].
    ghost: Vec<[f32; 4]>,
    reduce_shake: bool,
    neon: [[f32; 4]; 64],
    neon_tpl: Mesh,
    tail_tpl: Mesh,
}

fn showroom_s(track: &Track) -> f32 {
    12.0f32.min(track.length * 0.25)
}

fn flame_template() -> Mesh {
    let mut m = Mesh::new();
    let outer = [0.20, 0.72, 1.0, 1.0];
    let inner = [1.0, 0.92, 0.72, 1.0];
    for (x, col, r, tip_z) in [(-0.38f32, outer, 0.16f32, -3.75f32), (0.38, outer, 0.16, -3.75), (-0.38, inner, 0.08, -3.15), (0.38, inner, 0.08, -3.15)] {
        let base_z = -2.08;
        let sides = 6;
        let y = 0.52;
        for i in 0..sides {
            let a0 = i as f32 / sides as f32 * TAU;
            let a1 = (i + 1) as f32 / sides as f32 * TAU;
            let p0 = Vec3::new(x + a0.cos() * r, y + a0.sin() * r, base_z);
            let p1 = Vec3::new(x + a1.cos() * r, y + a1.sin() * r, base_z);
            let tip = Vec3::new(x, y, tip_z);
            let n = Vec3::new(a0.cos() + a1.cos(), 0.2, 0.25);
            m.tri(p0, p1, tip, n, col, 1.0, false);
        }
    }
    m
}

fn neon_template() -> Mesh {
    let mut m = Mesh::new();
    let n = Vec3::Y;
    let col = [1.0, 1.0, 1.0, 1.0];
    let (x, z) = (1.28f32, 2.35f32);
    let p = |sx: f32, sz: f32| Vec3::new(sx * x, 0.0, sz * z);
    for (a, b) in [((-1.0, -1.0), (-1.0, 1.0)), ((-1.0, 1.0), (1.0, 1.0)), ((1.0, 1.0), (1.0, -1.0)), ((1.0, -1.0), (-1.0, -1.0))] {
        m.tri(p(a.0, a.1), p(b.0, b.1), p(b.0 * 0.55, b.1 * 0.55), n, col, 1.0, false);
        m.tri(p(a.0, a.1), p(b.0 * 0.55, b.1 * 0.55), p(a.0 * 0.55, a.1 * 0.55), n, col, 1.0, false);
    }
    m
}

/// Two rear light bars in local car space (rear is -Z, see `car_template`).
/// White base with `paint = true` so `Mesh::append` tints them with the night glow colour.
fn tail_lights_template() -> Mesh {
    let mut m = Mesh::new();
    let white = [1.0, 1.0, 1.0, 1.0];
    for sx in [-1.0f32, 1.0] {
        m.box_at(Vec3::new(sx * 0.62, 0.74, -2.26), Vec3::new(0.26, 0.045, 0.03), white, 1.0, true);
    }
    m
}

fn sample_ghost(ghost: &[[f32; 4]], t: f32) -> Option<(f32, f32, f32)> {
    if ghost.len() < 2 || t < ghost[0][0] || t > ghost[ghost.len() - 1][0] {
        return None;
    }
    let i = ghost.partition_point(|p| p[0] <= t);
    if i == 0 || i >= ghost.len() {
        return None;
    }
    let a = ghost[i - 1];
    let b = ghost[i];
    let u = ((t - a[0]) / (b[0] - a[0]).max(1e-4)).clamp(0.0, 1.0);
    Some((a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u, a[3] + (b[3] - a[3]) * u))
}

impl Game {
    pub fn new(renderer: Renderer) -> Self {
        let track = Track::coast();
        let world = mesh::build_world(&track);
        let mut renderer = renderer;
        renderer.set_world(&world, track.length);
        renderer.set_theme(track.theme);
        Self {
            renderer,
            track,
            screens: SceneManager::new(),
            race: None,
            input: Input::default(),
            acc: 0.0,
            time: 0.0,
            attract_t: 0.0,
            cam: Camera::default(),
            cam_ready: false,
            cam_eye_rel: Vec3::ZERO,
            cam_look_rel: Vec3::ZERO,
            shake: 0.0,
            events: Vec::new(),
            dyn_mesh: Mesh::new(),
            car_tpl: mesh::car_template(),
            coin_tpl: mesh::coin_template(),
            flame_tpl: flame_template(),
            last_d: [0.0; 4],
            last_ok: [false; 4],
            lineup: [0, 2, 4, 6],
            tuning: CarTuning::default(),
            laps: 1,
            difficulty: Difficulty::Normal,
            obstacle_tpl: [
                mesh::obstacle_template(0),
                mesh::obstacle_template(1),
                mesh::obstacle_template(2),
            ],
            paints: [[0.0; 4]; 64],
            rims: [[0.0; 4]; 64],
            showroom: false,
            showroom_id: 0,
            showroom_t: 0.0,
            studio_active: false,
            world: world.clone(),
            podium_tpl: mesh::showroom_podium(),
            spin: [0.0; 4],
            car_draws: Vec::new(),
            fx: Fx::new(),
            sprites: Vec::new(),
            bursts: Vec::new(),
            plugins: PluginHost::new(),
            hitstop: 0.0,
            ghost: Vec::new(),
            reduce_shake: false,
            neon: [[0.0; 4]; 64],
            neon_tpl: neon_template(),
            tail_tpl: tail_lights_template(),
        }
    }

    pub fn select_track(&mut self, id: usize) {
        let track = Track::map(id % virazh_sim::MAP_COUNT);
        let world = mesh::build_world(&track);
        self.renderer.set_world(&world, track.length);
        self.renderer.set_theme(track.theme);
        self.world = world;
        self.track = track;
        self.studio_active = false;
        self.showroom = false;
        self.to_menu();
    }

    /// Selects a deterministic community seed track and rebuilds the world/theme.
    pub fn select_seed_track(&mut self, seed: u32) {
        let track = Track::from_seed(seed);
        let world = mesh::build_world(&track);
        self.renderer.set_world(&world, track.length);
        self.renderer.set_theme(track.theme);
        self.world = world;
        self.track = track;
        self.studio_active = false;
        self.showroom = false;
        self.to_menu();
    }

    pub fn seed_info_json(seed: u32) -> String {
        let t = Track::from_seed(seed);
        format!(
            "{{\"id\":{seed},\"name\":\"{}\",\"tagline\":\"{}\",\"length\":{:.0},\"biome\":\"{}\",\"accent\":\"{}\"}}",
            t.name,
            t.tagline,
            t.length,
            t.theme.biome.key(),
            t.theme.accent_hex
        )
    }

    pub fn maps_json() -> String {
        let mut out = String::from("[");
        for id in 0..virazh_sim::MAP_COUNT {
            let t = Track::map(id);
            if id > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{id},\"name\":\"{}\",\"tagline\":\"{}\",\"length\":{:.0},\"biome\":\"{}\",\"accent\":\"{}\"}}",
                t.name,
                t.tagline,
                t.length,
                t.theme.biome.key(),
                t.theme.accent_hex
            ));
        }
        out.push(']');
        out
    }

    pub fn set_lineup(&mut self, ids: [u32; 4]) {
        self.lineup = ids;
    }

    pub fn set_tuning(&mut self, speed: f32, accel: f32, handling: f32, nitro: f32, brake: f32) {
        self.tuning = CarTuning { speed, accel, handling, nitro, brake }.clamped();
    }

    /// Sets a body paint override (linear rgb + strength; a <= 0 restores stock paint).
    pub fn set_paint(&mut self, id: u32, r: f32, g: f32, b: f32, a: f32) {
        if let Some(p) = self.paints.get_mut(id as usize) {
            *p = [r.max(0.0), g.max(0.0), b.max(0.0), a.clamp(0.0, 1.0)];
        }
    }

    /// Sets a wheel finish override (linear rgb + strength; a <= 0 restores stock rims).
    pub fn set_rim(&mut self, id: u32, r: f32, g: f32, b: f32, a: f32) {
        if let Some(p) = self.rims.get_mut(id as usize) {
            let a = a.clamp(0.0, 1.0);
            *p = if a > 0.0 { [r.max(0.0), g.max(0.0), b.max(0.0), -a] } else { [0.0; 4] };
        }
    }

    /// Sets an underbody neon glow (linear rgb + strength; a <= 0 turns it off).
    pub fn set_neon(&mut self, id: u32, r: f32, g: f32, b: f32, a: f32) {
        if let Some(p) = self.neon.get_mut(id as usize) {
            *p = [r.max(0.0), g.max(0.0), b.max(0.0), a.clamp(0.0, 1.0)];
        }
    }

    pub fn set_fx(&mut self, reduce_shake: bool) {
        self.reduce_shake = reduce_shake;
        if reduce_shake {
            self.shake = 0.0;
        }
    }

    pub fn set_quality(&mut self, q: u8) {
        self.renderer.set_quality(q);
    }

    pub fn set_hd(&mut self, on: bool) {
        self.renderer.set_hd(on);
    }

    /// Ghost replay samples as a flat [t, s, d, heading] array; empty clears the ghost.
    pub fn set_ghost(&mut self, flat: &[f32]) {
        self.ghost.clear();
        for c in flat.chunks_exact(4) {
            if c.iter().all(|v| v.is_finite()) && c[0] >= 0.0 {
                self.ghost.push([c[0], c[1], c[2], c[3]]);
            }
        }
        self.ghost.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    }

    /// Enables the 3D showroom for `car_id` (or leaves it with a negative id).
    pub fn set_showroom(&mut self, car_id: i32) {
        if car_id >= 0 {
            self.showroom = true;
            self.showroom_id = car_id as u32;
            self.lineup[0] = self.showroom_id;
            self.showroom_t = 0.0;
            if !self.studio_active {
                let s = showroom_s(&self.track);
                let base = self.track.point(s, 0.0) + self.track.frame(s).up * ROAD_SURFACE_LIFT;
                let studio = mesh::build_studio(base);
                self.renderer.set_world(&studio, self.track.length);
                self.renderer.set_theme(virazh_sim::theme::STUDIO);
                self.studio_active = true;
            }
        } else {
            self.showroom = false;
            if self.studio_active {
                self.renderer.set_world(&self.world, self.track.length);
                self.renderer.set_theme(self.track.theme);
                self.studio_active = false;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load_car(&mut self, id: u32, vcar: &[u8], rgba: &[u8], w: u32, h: u32, detail: &[u8], dw: u32, dh: u32) -> Result<(), String> {
        self.renderer.load_car(id, vcar, rgba, w, h, detail, dw, dh)
    }

    pub fn set_input(&mut self, steer: f32, nitro: bool, brake: bool) {
        self.input = Input {
            steer: steer.clamp(-1.0, 1.0),
            nitro,
            brake,
        };
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.renderer.resize(w, h);
        self.cam.aspect = w as f32 / h.max(1) as f32;
    }

    pub fn set_laps(&mut self, laps: u32) {
        self.laps = laps.clamp(1, 99);
    }

    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
    }

    pub fn set_difficulty_level(&mut self, level: u32) {
        self.difficulty = Difficulty::from_u32(level);
    }

    pub fn start_race(&mut self) {
        let mut race = Race::with_options(self.track.clone(), self.tuning, self.laps, self.difficulty);
        self.events.clear();
        for ev in race.drain_events() {
            self.push_race_event(ev.kind, ev.value);
        }
        self.race = Some(race);
        self.screens.start_race();
        self.acc = 0.0;
        self.cam_ready = false;
        self.shake = 0.0;
        self.hitstop = 0.0;
        self.last_ok = [false; 4];
        self.input = Input::default();
        self.fx.clear();
        self.sprites.clear();
        self.bursts.clear();
    }

    pub fn to_menu(&mut self) {
        self.screens.enter_menu();
        self.race = None;
        self.cam_ready = false;
        self.shake = 0.0;
        self.hitstop = 0.0;
        self.time = 0.0;
        self.attract_t = 0.0;
        self.events.clear();
        self.fx.clear();
        self.sprites.clear();
        self.bursts.clear();
    }

    /// Force-finishes a live race with the current standings (event timers).
    pub fn finish_now(&mut self) {
        if let Some(mut race) = self.race.take() {
            race.finish_now();
            for ev in race.drain_events() {
                self.push_race_event(ev.kind, ev.value);
            }
            self.race = Some(race);
        }
    }

    /// Elimination event tick; returns 0 = rival removed, 1 = player out, 2 = win, 3 = no-op.
    pub fn elimination_tick(&mut self) -> i32 {
        let Some(mut race) = self.race.take() else { return 3 };
        let code = race.elimination_tick();
        for ev in race.drain_events() {
            self.push_race_event(ev.kind, ev.value);
        }
        self.race = Some(race);
        code
    }

    pub fn pause(&mut self) {
        self.screens.pause();
    }

    pub fn resume(&mut self) {
        self.screens.resume();
    }

    pub fn set_settings(&mut self, json: &str) -> String {
        let settings = Settings::from_json(json);
        self.plugins.set_settings(settings);
        settings.to_json()
    }

    pub fn settings_json(&self) -> String {
        self.plugins.settings().to_json()
    }

    pub fn audio_json(&mut self) -> String {
        self.plugins.drain_audio_json()
    }

    pub fn audio_cue(&mut self, id: &str) -> bool {
        self.plugins.audio_cue(id)
    }

    pub fn plugins_json(&self) -> String {
        self.plugins.ids_json()
    }

    fn push_race_event(&mut self, kind: EventKind, value: f32) {
        let (name, shake) = match kind {
            EventKind::Countdown => ("countdown", 0.0),
            EventKind::Go => ("go", 0.0),
            EventKind::Coin => ("coin", 0.05),
            EventKind::NearMiss => ("near_miss", 0.28),
            EventKind::Sector => ("sector", 0.0),
            EventKind::Lap => ("lap", 0.12),
            EventKind::NitroStart => ("nitro_start", 0.22),
            EventKind::NitroPerfect => ("nitro_perfect", 0.35),
            EventKind::NitroEnd => ("nitro_end", 0.0),
            EventKind::Takedown => ("takedown", 0.4),
            EventKind::Knockout => ("knockout", 0.55),
            EventKind::Smash => ("smash", 0.22),
            EventKind::Scrape => ("scrape", 0.14),
            EventKind::Crash => ("crash", 0.3 + (value / 15.0).clamp(0.0, 1.0) * 0.6),
            EventKind::WrongWay => ("wrong_way", 0.0),
            EventKind::Respawn => ("respawn", 0.35),
            EventKind::Finish => ("finish", 0.2),
        };
        if kind == EventKind::Respawn {
            self.cam_ready = false;
        }
        if kind == EventKind::Finish {
            self.screens.finish();
        }
        self.plugins.on_event(kind, value);
        if !self.reduce_shake && shake > 0.0 {
            self.shake = (self.shake + shake).min(1.2);
        }
        // Hit-stop: brief sim freeze on heavy impacts so hits land with weight.
        let hs = match kind {
            EventKind::Takedown => 0.055,
            EventKind::Knockout => 0.075,
            EventKind::Smash => 0.02,
            EventKind::Crash => 0.045,
            EventKind::NitroPerfect => 0.018,
            _ => 0.0,
        };
        if hs > 0.0 && self.screens.in_race() && !self.screens.paused() {
            self.hitstop = self.hitstop.max(hs);
        }
        match kind {
            EventKind::Takedown
            | EventKind::Knockout
            | EventKind::Smash
            | EventKind::Crash
            | EventKind::Coin
            | EventKind::NearMiss
            | EventKind::NitroStart
            | EventKind::NitroPerfect
            | EventKind::Respawn => self.bursts.push((kind, value)),
            _ => {}
        }
        self.events.push((name, value));
    }

    pub fn events_json(&mut self) -> String {
        let mut out = String::from("[");
        for (i, (k, v)) in self.events.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{{\"k\":\"{k}\",\"v\":{v:.2}}}"));
        }
        out.push(']');
        self.events.clear();
        out
    }

    pub fn frame(&mut self, dt_ms: f32) {
        let dt = (dt_ms / 1000.0).clamp(0.0, 0.1);
        let dt = if dt.is_finite() { dt } else { 0.0 };
        self.time += dt;
        self.shake = (self.shake - dt * 1.9).max(0.0);

        if self.screens.menu() {
            self.attract_t += dt;
            if self.showroom {
                self.showroom_t += dt;
            }
            self.update_attract_camera(dt);
        } else if self.screens.in_race() && !self.screens.paused() {
            let mut sim_dt = dt;
            if self.hitstop > 0.0 {
                let held = sim_dt.min(self.hitstop);
                self.hitstop -= held;
                sim_dt -= held;
            }
            self.acc = (self.acc + sim_dt).min(0.25);
            if let Some(mut race) = self.race.take() {
                while self.acc >= STEP {
                    race.step(STEP, self.input);
                    self.acc -= STEP;
                }
                for ev in race.drain_events() {
                    self.push_race_event(ev.kind, ev.value);
                }
                self.race = Some(race);
            }
            self.update_race_camera(dt);
        }

        let paused_now = self.screens.in_race() && self.screens.paused();
        let visual_dt = if paused_now { 0.0 } else { dt };
        if self.screens.in_race() {
            self.flush_bursts();
            if !paused_now {
                self.emit_continuous(visual_dt);
            }
        } else if visual_dt > 0.0 {
            self.fx.ambient_motes(visual_dt, self.cam.target);
        }
        self.fx.update(visual_dt);
        self.sprites.clear();
        self.fx.sprites(&mut self.sprites);
        self.build_dynamic(visual_dt);
        let (nitro_k, speed, speed_kmh, nitro_active, nitro_perfect) = match &self.race {
            Some(race) if self.screens.in_race() => {
                let k = if race.nitro_active { if race.nitro_perfect { 1.0 } else { 0.65 } } else { 0.0 };
                (k, (race.player.v.abs() / BASE_VMAX).clamp(0.0, 1.2), race.speed_kmh(), race.nitro_active, race.nitro_perfect)
            }
            _ => (0.0, 0.0, 0.0, false, false),
        };
        self.renderer
            .render(&self.cam, self.time, nitro_k, speed, &self.dyn_mesh, &self.car_draws, &self.sprites);
        let _ = nitro_perfect;
        let frame_info = FrameInfo {
            dt,
            screen: self.screens.screen(),
            speed_kmh,
            nitro: nitro_active,
            active: self.screens.race_live(),
        };
        self.plugins.on_frame(&frame_info);
    }

    /// Advances simulation without rendering (used by automated checks).
    pub fn fast_forward(&mut self, seconds: f32) {
        let mut left = seconds.max(0.0);
        while left > 0.0 {
            let mut dt = left.min(1.0 / 60.0);
            left -= dt;
            if self.hitstop > 0.0 {
                let held = dt.min(self.hitstop);
                self.hitstop -= held;
                dt -= held;
            }
            if dt <= 0.0 {
                continue;
            }
            self.time += dt;
            self.shake = (self.shake - dt * 1.9).max(0.0);
            if self.screens.menu() {
                self.attract_t += dt;
                if self.showroom {
                    self.showroom_t += dt;
                }
                self.update_attract_camera(dt);
            } else if self.screens.in_race() && !self.screens.paused() {
                self.acc = (self.acc + dt).min(0.25);
                if let Some(mut race) = self.race.take() {
                    while self.acc >= STEP {
                        race.step(STEP, self.input);
                        self.acc -= STEP;
                    }
                    for ev in race.drain_events() {
                        self.push_race_event(ev.kind, ev.value);
                    }
                    self.race = Some(race);
                }
                self.update_race_camera(dt);
            }
            self.fx.update(dt);
        }
        self.bursts.clear();
        let (speed_kmh, nitro) = match &self.race {
            Some(race) if self.screens.in_race() => (race.speed_kmh(), race.nitro_active),
            _ => (0.0, false),
        };
        self.plugins.on_frame(&FrameInfo {
            dt: 0.0,
            screen: self.screens.screen(),
            speed_kmh,
            nitro,
            active: self.screens.race_live(),
        });
    }

    /// Car pose for particle emission: pos, fw, right, up.
    fn player_basis(&self) -> Option<(Vec3, Vec3, Vec3, Vec3)> {
        let race = self.race.as_ref()?;
        let p = &race.player;
        let f = self.track.frame(p.s);
        let yaw = race.heading;
        let roll = -race.steer_cur * if race.drift { 0.17 } else { 0.085 };
        let (r, u, fw) = rotated_basis(f.right, f.up, f.tangent, yaw, 0.0, roll);
        let pos = self.track.point(p.s, p.d) + f.up * ROAD_SURFACE_LIFT;
        Some((pos, fw, r, u))
    }

    fn emit_continuous(&mut self, dt: f32) {
        let Some(race) = &self.race else { return };
        if race.phase == Phase::Countdown || race.wreck_timer > 0.0 {
            return;
        }
        let (v, vd, drift, nitro, perfect) = (
            race.player.v,
            race.player_vd + race.player.v * race.heading.sin(),
            race.drift,
            race.nitro_active,
            race.nitro_perfect,
        );
        let Some((pos, fw, r, u)) = self.player_basis() else { return };
        if drift {
            self.fx.drift_emit(dt, pos, fw, r, u, vd);
        } else if !nitro {
            self.fx.road_dust(dt, pos, fw, r, u, v);
        }
        if nitro {
            self.fx.nitro_emit(dt, pos, fw, r, u, perfect);
        }
    }

    fn flush_bursts(&mut self) {
        if self.bursts.is_empty() {
            return;
        }
        let bursts = std::mem::take(&mut self.bursts);
        let Some((pos, fw, r, u)) = self.player_basis() else { return };
        for (kind, value) in bursts {
            match kind {
                EventKind::Crash | EventKind::Knockout => self.fx.burst_crash(pos, fw, r, u),
                EventKind::Smash => self.fx.burst_smash(pos + fw * 2.4, fw, r, u),
                EventKind::Coin => self.fx.burst_coin(pos + fw * 2.0 + u * 1.1),
                EventKind::NearMiss | EventKind::Takedown => self.fx.burst_near_miss(pos, fw, r, u, value),
                EventKind::NitroStart => self.fx.burst_nitro(pos, fw, r, u, false),
                EventKind::NitroPerfect => self.fx.burst_nitro(pos, fw, r, u, true),
                EventKind::Respawn => self.fx.burst_respawn(pos, u),
                _ => {}
            }
        }
    }

    fn attract_car(&self, i: usize) -> (f32, f32, f32) {
        let t = self.attract_t;
        let span = self.track.length - 160.0;
        let base = (t * 27.0) % span + 80.0;
        let s = base - (3 - i) as f32 * 11.0;
        let h = self.track.half_width;
        let lane = [-2.0 / 3.0 * h, 2.0 / 3.0 * h, 0.0, -2.0 / 3.0 * h][i];
        let d = lane + (t * 0.55 + i as f32 * 1.7).sin() * 0.42;
        let dd = (t * 0.55 + i as f32 * 1.7).cos() * 0.42 * 0.55;
        let yaw = (dd / 27.0).atan();
        (s, d, yaw)
    }

    fn update_showroom_camera(&mut self) {
        let s = showroom_s(&self.track);
        let f = self.track.frame(s);
        let center = self.track.point(s, 0.0) + f.up * ROAD_SURFACE_LIFT + Vec3::Y * 0.12;
        let orbit = 0.62 + (self.showroom_t * 0.16).sin() * 0.28;
        let dir = f.tangent * orbit.cos() + f.right * orbit.sin();
        let portrait = self.renderer.aspect() < 0.8;
        let dist = if portrait { 7.4 } else { 6.4 };
        self.cam.eye = center + dir * dist + Vec3::Y * if portrait { 1.35 } else { 1.3 };
        self.cam.target = center + Vec3::Y * 0.75;
        self.cam.fov_y = 38f32.to_radians();
        self.cam.roll = 0.0;
        self.cam.aspect = self.renderer.aspect();
        self.cam_ready = true;
    }

    fn update_attract_camera(&mut self, _dt: f32) {
        if self.showroom {
            self.update_showroom_camera();
            return;
        }
        let (s, d, _) = self.attract_car(0);
        let f = self.track.frame(s);
        let car_pos = self.track.point(s, d) + Vec3::Y * 0.4;
        let sweep = (self.attract_t * 0.22).sin() * 0.28;
        let (ss, cs) = sweep.sin_cos();
        // Mostly behind the car with a slight lateral sweep so the eye stays over the road,
        // clear of promenade lamps and palms.
        let side = f.tangent * cs + f.right * (ss * 0.45);
        let eye = car_pos - side * 10.0 + f.up * 3.9;
        let portrait = self.renderer.aspect() < 0.8;
        // Portrait: frame the hero car in the gap between the garage and START.
        let (lead, look_up) = if portrait { (0.0, 3.2) } else { (9.0, 0.9) };
        let look = car_pos + f.tangent * lead + f.up * look_up;
        // Rig is analytic and already smooth: apply directly so the hero stays framed
        // instead of trailing the moving car through exponential smoothing.
        self.cam.eye = eye;
        self.cam.target = look;
        self.cam.fov_y = 58f32.to_radians();
        self.cam.roll = f.bank * 0.35;
        self.cam.aspect = self.renderer.aspect();
        self.cam_ready = true;
    }

    fn update_race_camera(&mut self, dt: f32) {
        let Some(race) = &self.race else { return };
        let p = &race.player;
        let f = self.track.frame(p.s);
        let yaw = race.heading;
        let roll = -race.steer_cur * if race.drift { 0.17 } else { 0.085 };
        let (_r, u, fw) = rotated_basis(f.right, f.up, f.tangent, yaw, 0.0, roll);
        let pos = self.track.point(p.s, p.d) + f.up * ROAD_SURFACE_LIFT;

        let norm = p.v / 61.0;
        let nitro_k = if race.nitro_active { if race.nitro_perfect { 1.0 } else { 0.6 } } else { 0.0 };
        let back = 5.2 - nitro_k * 0.5 + (1.0 - norm) * 0.3;
        // Desired rig in car-relative space: the car's own translation is fed
        // forward every frame, so smoothing only settles the trailing offsets
        // and the car never drifts away from the camera with speed.
        let eye_rel = -fw * back + u * (2.45 + nitro_k * 0.12);
        let look_rel = fw * 8.0 + u * 1.05;
        let fov = 60f32.to_radians() + nitro_k * 8f32.to_radians() + norm * 4f32.to_radians();
        let roll_des = race.steer_cur * 0.045 + f.bank * 0.45;

        if !self.cam_ready {
            self.cam_eye_rel = eye_rel;
            self.cam_look_rel = look_rel;
            self.cam.fov_y = fov;
            self.cam.roll = roll_des;
            self.cam_ready = true;
        } else {
            let k = 1.0 - (-dt * 9.0).exp();
            let kf = 1.0 - (-dt * 6.0).exp();
            self.cam_eye_rel += (eye_rel - self.cam_eye_rel) * k;
            self.cam_look_rel += (look_rel - self.cam_look_rel) * kf;
            self.cam.fov_y += (fov - self.cam.fov_y) * kf;
            self.cam.roll += (roll_des - self.cam.roll) * k;
        }
        self.cam.eye = pos + self.cam_eye_rel;
        self.cam.target = pos + self.cam_look_rel;
        self.cam.aspect = self.renderer.aspect();

        // camera shake
        if self.shake > 0.001 && !self.reduce_shake {
            let t = self.time;
            let a = self.shake * self.shake;
            let off = Vec3::new(
                (t * 47.0).sin() * 0.22,
                (t * 53.0 + 1.3).sin() * 0.18,
                (t * 41.0 + 2.1).sin() * 0.12,
            ) * a;
            // apply only for this frame's render; undo next frame by recomputing from smooth state
            self.cam.eye += off;
            self.cam.roll += (t * 43.0).sin() * 0.025 * a;
        }
    }

    fn append_car(&mut self, s: f32, d: f32, lift: f32, yaw: f32, pitch: f32, roll: f32, slot: usize, flame: f32, speed: f32, dt: f32, steer: f32) {
        let f = self.track.frame(s);
        let (r, u, fw) = rotated_basis(f.right, f.up, f.tangent, yaw, pitch, roll);
        let pos = self.track.point(s, d) + f.up * (lift + ROAD_SURFACE_LIFT);
        let model = basis_matrix(pos, r, u, fw);
        let slot = slot.min(3);
        let car_id = self.lineup[slot];
        self.dyn_mesh.blob_shadow(&model);
        if self.renderer.has_car(car_id) {
            self.spin[slot] = (self.spin[slot] + speed * dt) % 100000.0;
            let paint = self.paints.get(car_id as usize).copied().unwrap_or([0.0; 4]);
            let rim = self.rims.get(car_id as usize).copied().unwrap_or([0.0; 4]);
            self.car_draws.push(CarRender { car_id, model, steer, spin: self.spin[slot], paint, rim });
        } else {
            let col = CAR_COLORS[slot];
            self.dyn_mesh.append(&self.car_tpl, &model, Some(col));
        }
        let nc = self.neon.get(car_id as usize).copied().unwrap_or([0.0; 4]);
        if nc[3] > 0.01 {
            let nm = Mat4::from_translation(Vec3::new(0.0, 0.035, 0.0)) * model;
            self.dyn_mesh.append(&self.neon_tpl, &nm, Some([nc[0], nc[1], nc[2], 1.0]));
        }
        if flame > 0.02 {
            let flick = 0.85 + 0.15 * (self.time * 43.0 + slot as f32).sin();
            let scaled = model * Mat4::from_scale(Vec3::new(1.0, 1.0, (flame * flick).clamp(0.0, 1.6)));
            self.dyn_mesh.append(&self.flame_tpl, &scaled, None);
        }
        // night race: glowing tail bars + additive lamp halo around every car
        if self.screens.in_race() && self.track.theme.night > 0.35 {
            self.dyn_mesh.append(&self.tail_tpl, &model, Some([1.35, 0.055, 0.035, 1.0]));
            let rear = model.transform_point3(Vec3::new(0.0, 0.78, -2.36));
            self.sprites.push(Sprite { pos: rear, size: 1.0, color: [0.10, 0.008, 0.005, 0.0], seed: 0.0, wisp: 0.0 });
            for sx in [-1.0f32, 1.0] {
                let tp = model.transform_point3(Vec3::new(sx * 0.62, 0.74, -2.32));
                self.sprites.push(Sprite { pos: tp, size: 0.55, color: [0.16, 0.014, 0.008, 0.0], seed: 0.0, wisp: 0.0 });
                let hp = model.transform_point3(Vec3::new(sx * 0.60, 0.64, 2.32));
                self.sprites.push(Sprite { pos: hp, size: 1.0, color: [0.14, 0.11, 0.065, 0.0], seed: 0.0, wisp: 0.0 });
            }
        }
    }

    fn build_dynamic(&mut self, dt: f32) {
        self.dyn_mesh.verts.clear();
        self.dyn_mesh.idx.clear();
        self.car_draws.clear();
        if self.screens.menu() {
            if self.showroom {
                let s = showroom_s(&self.track);
                let base = self.track.point(s, 0.0) + self.track.frame(s).up * ROAD_SURFACE_LIFT;
                self.lineup[0] = self.showroom_id;
                let podium = Mat4::from_translation(Vec3::new(base.x, base.y + 0.02, base.z));
                self.dyn_mesh.append(&self.podium_tpl, &podium, None);
                self.append_car(s, 0.0, 0.06, self.showroom_t * 0.42, 0.0, 0.0, 0, 0.0, 0.0, dt, 0.0);
            } else {
                for i in 0..4 {
                    let (s, d, yaw) = self.attract_car(i);
                    let roll = (self.attract_t * 0.9 + i as f32).sin() * 0.03;
                    self.append_car(s, d, 0.0, yaw, 0.0, roll, i, 0.0, 27.0, dt, 0.0);
                }
            }
        } else if self.screens.in_race() {
            {
                if let Some(race) = self.race.take() {
                    // coins
                    let ps = race.player.s;
                    for c in &race.coins {
                        if c.taken || c.s < ps - 20.0 || c.s > ps + 200.0 {
                            continue;
                        }
                        let f = self.track.frame(c.s);
                        let bob = (self.time * 2.4 + c.s * 0.11).sin() * 0.12;
                        let pos = self.track.point(c.s, c.d) + Vec3::Y * (1.15 + bob);
                        let ang = self.time * 3.2 + c.s * 0.05;
                        let model = Mat4::from_translation(pos) * Mat4::from_rotation_y(ang) * Mat4::from_rotation_x(f.bank * 0.0);
                        self.dyn_mesh.append(&self.coin_tpl, &model, None);
                    }
                    // destructible roadworks ahead of the player
                    for o in &race.obstacles {
                        if o.broken || o.s < ps - 20.0 || o.s > ps + 220.0 {
                            continue;
                        }
                        let f = self.track.frame(o.s);
                        let pos = self.track.point(o.s, o.d) + f.up * ROAD_SURFACE_LIFT;
                        let (r, u, fw) = rotated_basis(f.right, f.up, f.tangent, 0.0, 0.0, 0.0);
                        let model = basis_matrix(pos, r, u, fw);
                        self.dyn_mesh.blob_shadow(&model);
                        self.dyn_mesh.append(&self.obstacle_tpl[(o.kind as usize) % 3], &model, None);
                    }
                    // AI cars (knocked-down rivals spin out like wrecked cars)
                    let dt = 1.0 / 60.0;
                    for (i, a) in race.ai.iter().enumerate() {
                        let idx = i + 1;
                        let dd = if self.last_ok[idx] { (a.d - self.last_d[idx]).clamp(-2.0, 2.0) } else { 0.0 };
                        let yaw = (dd / dt / a.v.max(8.0)).atan().clamp(-0.55, 0.55);
                        let (lift, pitch, roll, flame) = if a.stun > 0.0 || a.wreck > 0.0 {
                            let t = self.time * 11.0 + a.lane_phase;
                            let k = (a.stun / 1.6).clamp(0.25, 1.0);
                            (0.12 + t.sin().abs() * 0.28 * k, t.sin() * 0.85 * k, t.cos() * 1.15 * k, 0.0)
                        } else {
                            let fl = if a.nitro_t > 0.0 { 0.85 } else { 0.0 };
                            (0.0, 0.0, 0.0, fl)
                        };
                        self.append_car(a.s, a.d, lift, yaw, pitch, roll, a.color as usize, flame, a.v, dt, (yaw * 1.8).clamp(-1.0, 1.0));
                        self.last_d[idx] = a.d;
                        self.last_ok[idx] = true;
                    }
                    // player
                    let p = race.player.clone();
                    let yaw = race.heading;
                    let roll = -race.steer_cur * if race.drift { 0.17 } else { 0.085 };
                    if race.wreck_timer > 0.0 {
                        // wrecked car tumbles on the road instead of vanishing
                        let t = race.wreck_timer * 9.0;
                        self.append_car(
                            p.s,
                            p.d,
                            0.16 + (t * 0.8).sin().abs() * 0.34,
                            yaw,
                            (t * 0.85).sin() * 1.15,
                            t.cos() * 1.35,
                            0,
                            0.0,
                            p.v,
                            dt,
                            0.0,
                        );
                    } else {
                        let blink = race.invuln > 0.0 && ((self.time * 12.0) as i32) % 2 == 0 && race.phase != Phase::Countdown;
                        if !blink {
                            let flame = if race.nitro_active {
                                if race.nitro_perfect { 1.25 } else { 0.85 }
                            } else {
                                0.0
                            };
                            self.append_car(p.s, p.d, 0.0, yaw, 0.0, roll, 0, flame, p.v, dt, race.steer_cur);
                        }
                    }
                    if race.phase == Phase::Racing && !self.ghost.is_empty() {
                        if let Some((gs, gd, gh)) = sample_ghost(&self.ghost, race.time) {
                            let loop_len = race.track.length;
                            let f = self.track.frame(gs.rem_euclid(loop_len));
                            let (gr, gu, gfw) = rotated_basis(f.right, f.up, f.tangent, gh, 0.0, 0.0);
                            let gpos = self.track.point(gs, gd) + f.up * (ROAD_SURFACE_LIFT + 0.012);
                            let gmodel = basis_matrix(gpos, gr, gu, gfw);
                            self.dyn_mesh.append(&self.car_tpl, &gmodel, Some([0.35, 0.92, 1.0, 1.0]));
                        }
                    }
                    self.race = Some(race);
                }
            }
        }
    }

    fn ghost_delta(&self, race: &Race) -> Option<f32> {
        if self.ghost.len() < 2 || race.player.s < 1.0 || race.phase == Phase::Countdown {
            return None;
        }
        let target = race.player.s;
        for w in self.ghost.windows(2) {
            if w[0][1] <= target && w[1][1] >= target && w[1][1] > w[0][1] {
                let u = (target - w[0][1]) / (w[1][1] - w[0][1]);
                let tg = w[0][0] + (w[1][0] - w[0][0]) * u;
                return Some(race.time - tg);
            }
        }
        let last = self.ghost[self.ghost.len() - 1];
        if target > last[1] {
            return Some(race.time - last[0]);
        }
        None
    }

    pub fn hud_json(&self) -> String {
        match (self.screens.in_race(), &self.race) {
            (true, Some(race)) => {
                let phase = match race.phase {
                    Phase::Countdown => "countdown",
                    Phase::Racing => "racing",
                    Phase::Finished => "finished",
                };
                let rivals: Vec<String> = race
                    .ai
                    .iter()
                    .map(|a| format!("[{:.1},{:.2}]", a.s.rem_euclid(race.track.length), a.d))
                    .collect();
                let ghost_delta = self.ghost_delta(race);
                format!(
                    "{{\"scene\":\"race\",\"paused\":{},\"phase\":\"{}\",\"speed\":{:.0},\"nitro\":{:.3},\"nitroActive\":{},\"nitroPerfect\":{},\"nitroStage\":{},\"drift\":{},\"place\":{},\"total\":{},\"progress\":{:.4},\"lap\":{},\"laps\":{},\"time\":{:.2},\"coins\":{},\"countdown\":{},\"finishPlace\":{},\"finishTime\":{:.2},\"wreck\":{},\"wrongWay\":{},\"wrongIn\":{:.2},\"damage\":{:.1},\"nearMisses\":{},\"invuln\":{:.2},\"s\":{:.1},\"d\":{:.2},\"heading\":{:.3},\"rivals\":[{}],\"hasGhost\":{},\"ghostDelta\":{:.2},\"scrape\":{},\"hitstop\":{:.2},\"driftTime\":{:.2},\"driftTotal\":{:.2},\"driftBest\":{:.2},\"perfectNitros\":{},\"takedowns\":{},\"knockouts\":{},\"smashes\":{},\"difficulty\":\"{}\",\"elimAi\":{},\"playerOut\":{}}}",
                    self.screens.paused(),
                    phase,
                    race.speed_kmh(),
                    race.nitro,
                    race.nitro_active,
                    race.nitro_perfect,
                    race.nitro_stage,
                    race.drift,
                    race.place(),
                    1 + race.ai.len(),
                    race.progress(),
                    race.lap,
                    race.laps,
                    race.time,
                    race.coins_taken,
                    if race.phase == Phase::Countdown { race.countdown.ceil() as i32 } else { 0 },
                    race.finish_place,
                    race.finish_time,
                    race.wreck_timer > 0.0,
                    race.wrong_way,
                    race.wrong_way_remaining(),
                    race.damage,
                    race.near_misses,
                    race.invuln,
                    race.player.s.rem_euclid(race.track.length),
                    race.player.d,
                    race.heading,
                    rivals.join(","),
                    !self.ghost.is_empty(),
                    ghost_delta.unwrap_or(0.0),
                    race.scraping(),
                    self.hitstop,
                    race.drift_time,
                    race.drift_total,
                    race.drift_best,
                    race.perfect_nitros,
                    race.knockdowns,
                    race.knockouts,
                    race.smashes,
                    race.difficulty.key(),
                    race.eliminated_ai,
                    race.player_out,
                )
            }
            _ => "{\"scene\":\"menu\"}".to_string(),
        }
    }

    /// Minimap geometry for a track: closed centreline polyline plus metadata.
    fn shape_json(track: &Track) -> String {
        let n = 256usize;
        let mut out = format!(
            "{{\"id\":{},\"length\":{:.1},\"half\":{:.2},\"pts\":[",
            track.id, track.length, track.half_width
        );
        for i in 0..n {
            let p = track.center(i as f32 / n as f32 * track.length);
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{:.2},{:.2}", p.x, p.z));
        }
        out.push_str("]}");
        out
    }

    pub fn map_shape_json(id: usize) -> String {
        Self::shape_json(&Track::map(id))
    }

    /// Minimap geometry of the currently selected track (built-in or seed).
    pub fn track_shape_json(&self) -> String {
        Self::shape_json(&self.track)
    }

    pub fn dbg_json(&self) -> String {
        match &self.race {
            Some(race) => format!(
                "{{\"s\":{:.2},\"d\":{:.2},\"v\":{:.2},\"heading\":{:.3},\"offroad\":{},\"limit\":{:.2},\"vd\":{:.2},\"steer\":{:.2},\"inputSteer\":{:.2},\"inputNitro\":{},\"inputBrake\":{},\"phase\":\"{:?}\",\"damage\":{:.1},\"wreck\":{},\"wrongWay\":{},\"wrongIn\":{:.2},\"hitCd\":{:.2}}}",
                race.player.s, race.player.d, race.player.v, race.heading, race.offroad(), race.lateral_limit(), race.player_vd, race.steer_cur, self.input.steer, self.input.nitro, self.input.brake, race.phase,
                race.damage, race.wreck_timer > 0.0, race.wrong_way, race.wrong_way_remaining(), race.hit_cd
            ),
            None => "{}".to_string(),
        }
    }

    pub fn info(&self) -> String {
        format!("{} | screen {}x{} | aspect {:.3}", self.renderer.info, self.renderer.width(), self.renderer.height(), self.renderer.aspect())
    }
}
