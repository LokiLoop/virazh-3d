//! Engine-agnostic audio mixing logic: maps simulation events to sound cues and
//! computes engine state. The WebAudio backend consumes `drain_json()` output.

use virazh_core::Settings;
use virazh_sim::EventKind;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub id: &'static str,
    pub gain: f32,
    pub pitch: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineState {
    pub on: bool,
    pub rpm: f32,
    pub gain: f32,
    pub nitro: bool,
}

pub struct Mixer {
    pub settings: Settings,
    pub engine: EngineState,
    cues: Vec<Cue>,
    seq: u32,
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            settings: Settings::default(),
            engine: EngineState { on: false, rpm: 0.16, gain: 0.0, nitro: false },
            cues: Vec::new(),
            seq: 0,
        }
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    pub fn sfx_enabled(&self) -> bool {
        self.settings.sfx && !self.settings.muted && self.settings.sfx_vol > 0
    }

    fn push(&mut self, id: &'static str, gain: f32, pitch: f32) {
        if self.sfx_enabled() {
            self.cues.push(Cue { id, gain, pitch });
        }
    }

    pub fn on_event(&mut self, kind: EventKind, value: f32) {
        let (id, gain, pitch) = match kind {
            EventKind::Countdown => {
                let id = match value.clamp(1.0, 3.0).round() as i32 {
                    1 => "countdown_1",
                    2 => "countdown_2",
                    _ => "countdown_3",
                };
                (id, 0.8, 1.0)
            }
            EventKind::Go => ("countdown_go", 0.9, 1.0),
            EventKind::Coin => {
                let pitch = [0.97, 1.0, 1.03][self.seq as usize % 3];
                self.seq = self.seq.wrapping_add(1);
                ("coin", 0.55, pitch)
            }
            EventKind::NearMiss => ("near_miss", 0.7, 1.0),
            EventKind::Sector => ("sector", 0.6, 1.0),
            EventKind::Lap => ("sector", 0.75, 1.0),
            EventKind::NitroStart => ("nitro_start", 0.8, 1.0),
            EventKind::NitroPerfect => ("nitro_perfect", 0.95, 1.0),
            EventKind::NitroEnd => return,
            EventKind::Takedown => ("near_miss", 0.9, 0.78),
            EventKind::Knockout => ("crash", 1.0, 0.72),
            EventKind::Smash => ("crash", 0.6, 1.28),
            EventKind::Crash => ("crash", 0.55 + (value / 15.0).clamp(0.0, 1.0) * 0.45, 1.0),
            EventKind::WrongWay => return,
            EventKind::Scrape => return,
            EventKind::Respawn => ("respawn", 0.55, 1.0),
            EventKind::Finish => {
                let id = match value.round() as i32 {
                    1 => "finish_1st",
                    2 => "finish_2nd",
                    3 => "finish_3rd",
                    _ => "finish_lose",
                };
                (id, 0.9, 1.0)
            }
        };
        self.push(id, gain, pitch);
    }

    /// Plays a UI cue. Returns false for unknown ids.
    pub fn ui(&mut self, id: &str) -> bool {
        let cue = match id {
            "click" => "ui_click",
            "confirm" => "ui_confirm",
            "deny" => "ui_deny",
            "pause" => "ui_pause",
            "play" => "ui_play",
            _ => return false,
        };
        self.push(cue, 0.6, 1.0);
        true
    }

    /// Updates engine synth state from the current race telemetry.
    pub fn set_engine(&mut self, speed_kmh: f32, nitro: bool, on: bool) {
        let s = (speed_kmh / 300.0).clamp(0.0, 1.0);
        let rpm = (0.16 + 0.84 * s + if nitro { 0.08 } else { 0.0 }).min(1.2);
        let gain = if on && self.sfx_enabled() {
            0.10 + 0.24 * (speed_kmh / 220.0).clamp(0.0, 1.0) + if nitro { 0.08 } else { 0.0 }
        } else {
            0.0
        };
        self.engine = EngineState { on: on && self.sfx_enabled(), rpm, gain, nitro };
    }

    /// Serialises pending cues and persistent state, then clears the queue.
    pub fn drain_json(&mut self) -> String {
        let mut out = String::from("{\"cues\":[");
        for (i, c) in self.cues.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":\"{}\",\"gain\":{:.3},\"pitch\":{:.3}}}",
                c.id, c.gain, c.pitch
            ));
        }
        out.push_str(&format!(
            "],\"engine\":{{\"on\":{},\"rpm\":{:.3},\"gain\":{:.3},\"nitro\":{}}},\"music\":{},\"sfx\":{},\"muted\":{}}}",
            self.engine.on, self.engine.rpm, self.engine.gain, self.engine.nitro,
            self.settings.music, self.settings.sfx, self.settings.muted
        ));
        self.cues.clear();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(m: &Mixer) -> Vec<&'static str> {
        m.cues().iter().map(|c| c.id).collect()
    }

    #[test]
    fn maps_race_events() {
        let mut m = Mixer::new();
        m.on_event(EventKind::Countdown, 3.0);
        m.on_event(EventKind::Countdown, 2.0);
        m.on_event(EventKind::Countdown, 1.0);
        m.on_event(EventKind::Go, 0.0);
        m.on_event(EventKind::Coin, 0.0);
        m.on_event(EventKind::Coin, 0.0);
        m.on_event(EventKind::NitroEnd, 0.0);
        m.on_event(EventKind::Finish, 1.0);
        assert_eq!(
            ids(&m),
            vec!["countdown_3", "countdown_2", "countdown_1", "countdown_go", "coin", "coin", "finish_1st"]
        );
        assert_ne!(m.cues()[4].pitch, m.cues()[5].pitch);
        m.on_event(EventKind::Finish, 4.0);
        assert_eq!(m.cues().last().unwrap().id, "finish_lose");
    }

    #[test]
    fn honors_mute_and_sfx_toggle() {
        let mut m = Mixer::new();
        m.settings.muted = true;
        m.on_event(EventKind::Crash, 0.0);
        assert!(m.ui("click"));
        assert!(!m.ui("unknown"));
        m.set_engine(200.0, true, true);
        assert!(m.cues().is_empty());
        assert_eq!(m.engine.gain, 0.0);
        assert!(!m.engine.on);
        m.settings.muted = false;
        m.settings.sfx = false;
        m.on_event(EventKind::Crash, 0.0);
        assert!(m.cues().is_empty());
        m.settings.sfx = true;
        m.on_event(EventKind::Crash, 15.0);
        assert_eq!(ids(&m), vec!["crash"]);
        assert!(m.cues()[0].gain > 0.6);
    }

    #[test]
    fn engine_follows_speed_and_nitro() {
        let mut m = Mixer::new();
        m.set_engine(0.0, false, true);
        let idle = m.engine;
        assert!(idle.on && idle.gain > 0.0 && idle.rpm < 0.3);
        m.set_engine(220.0, false, true);
        let fast = m.engine;
        assert!(fast.rpm > idle.rpm && fast.gain > idle.gain);
        m.set_engine(220.0, true, true);
        assert!(m.engine.rpm > fast.rpm && m.engine.gain > fast.gain && m.engine.nitro);
        m.set_engine(0.0, false, false);
        assert!(!m.engine.on && m.engine.gain == 0.0);
    }

    #[test]
    fn drain_serialises_and_clears() {
        let mut m = Mixer::new();
        m.on_event(EventKind::Coin, 0.0);
        m.set_engine(150.0, false, true);
        m.settings.music = false;
        let json = m.drain_json();
        assert!(json.contains("\"id\":\"coin\""));
        assert!(json.contains("\"engine\":{\"on\":true"));
        assert!(json.contains("\"music\":false"));
        assert!(m.cues().is_empty());
        let json2 = m.drain_json();
        assert!(json2.contains("\"cues\":[]"));
        assert!(json2.contains("\"engine\":{\"on\":true"));
    }
}
