//! Plugin host: game events and per-frame telemetry fan out to registered plugins.
//! The built-in AudioPlugin wires the mixer to the simulation.

use virazh_audio::Mixer;
use virazh_core::{Screen, Settings};
use virazh_sim::EventKind;

#[derive(Clone, Copy, Debug)]
pub struct FrameInfo {
    pub dt: f32,
    pub screen: Screen,
    pub speed_kmh: f32,
    pub nitro: bool,
    pub active: bool,
}

pub trait Plugin {
    fn id(&self) -> &'static str;
    fn on_event(&mut self, _kind: EventKind, _value: f32) {}
    fn on_frame(&mut self, _info: &FrameInfo) {}
    fn audio(&mut self) -> Option<&mut Mixer> {
        None
    }
    fn audio_ref(&self) -> Option<&Mixer> {
        None
    }
}

pub struct AudioPlugin {
    mixer: Mixer,
}

impl AudioPlugin {
    pub fn new() -> Self {
        Self { mixer: Mixer::new() }
    }
}

impl Default for AudioPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for AudioPlugin {
    fn id(&self) -> &'static str {
        "audio"
    }

    fn on_event(&mut self, kind: EventKind, value: f32) {
        self.mixer.on_event(kind, value);
    }

    fn on_frame(&mut self, info: &FrameInfo) {
        self.mixer.set_engine(info.speed_kmh, info.nitro, info.active);
    }

    fn audio(&mut self) -> Option<&mut Mixer> {
        Some(&mut self.mixer)
    }

    fn audio_ref(&self) -> Option<&Mixer> {
        Some(&self.mixer)
    }
}

pub struct PluginHost {
    plugins: Vec<Box<dyn Plugin>>,
}

impl Default for PluginHost {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginHost {
    pub fn new() -> Self {
        Self { plugins: vec![Box::new(AudioPlugin::new())] }
    }

    pub fn register(&mut self, plugin: Box<dyn Plugin>) {
        self.plugins.push(plugin);
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.plugins.iter().map(|p| p.id()).collect()
    }

    pub fn ids_json(&self) -> String {
        let ids: Vec<String> = self.plugins.iter().map(|p| format!("\"{}\"", p.id())).collect();
        format!("[{}]", ids.join(","))
    }

    pub fn on_event(&mut self, kind: EventKind, value: f32) {
        for p in &mut self.plugins {
            p.on_event(kind, value);
        }
    }

    pub fn on_frame(&mut self, info: &FrameInfo) {
        for p in &mut self.plugins {
            p.on_frame(info);
        }
    }

    pub fn audio(&mut self) -> Option<&mut Mixer> {
        self.plugins.iter_mut().find_map(|p| p.audio())
    }

    pub fn audio_ref(&self) -> Option<&Mixer> {
        self.plugins.iter().find_map(|p| p.audio_ref())
    }

    pub fn audio_cue(&mut self, id: &str) -> bool {
        match self.audio() {
            Some(m) => m.ui(id),
            None => false,
        }
    }

    pub fn drain_audio_json(&mut self) -> String {
        match self.audio() {
            Some(m) => m.drain_json(),
            None => Mixer::new().drain_json(),
        }
    }

    pub fn settings(&self) -> Settings {
        self.audio_ref().map(|m| m.settings).unwrap_or_default()
    }

    pub fn set_settings(&mut self, settings: Settings) {
        if let Some(m) = self.audio() {
            m.settings = settings;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counter {
        events: usize,
        frames: usize,
    }

    impl Plugin for Counter {
        fn id(&self) -> &'static str {
            "counter"
        }
        fn on_event(&mut self, _kind: EventKind, _value: f32) {
            self.events += 1;
        }
        fn on_frame(&mut self, _info: &FrameInfo) {
            self.frames += 1;
        }
    }

    #[test]
    fn audio_plugin_receives_events_and_frames() {
        let mut host = PluginHost::new();
        assert_eq!(host.ids(), vec!["audio"]);
        assert_eq!(host.ids_json(), "[\"audio\"]");
        host.on_event(EventKind::Crash, 0.0);
        let info = FrameInfo { dt: 0.016, screen: Screen::Race, speed_kmh: 180.0, nitro: true, active: true };
        host.on_frame(&info);
        let json = host.drain_audio_json();
        assert!(json.contains("\"id\":\"crash\""), "{json}");
        assert!(json.contains("\"engine\":{\"on\":true"), "{json}");
        assert!(json.contains("\"nitro\":true"), "{json}");
        assert!(!host.drain_audio_json().contains("crash"));
    }

    #[test]
    fn settings_and_ui_cues() {
        let mut host = PluginHost::new();
        assert_eq!(host.settings(), Settings::default());
        host.set_settings(Settings { music: false, sfx: true, muted: true, ..Settings::default() });
        assert!(host.settings().muted);
        assert!(host.audio_cue("click"));
        assert!(!host.audio_cue("nope"));
        assert!(host.drain_audio_json().contains("\"cues\":[]"));
        host.set_settings(Settings::default());
        assert!(host.audio_cue("confirm"));
        assert!(host.drain_audio_json().contains("ui_confirm"));
    }

    #[test]
    fn registers_custom_plugins() {
        let mut host = PluginHost::new();
        host.register(Box::new(Counter { events: 0, frames: 0 }));
        assert_eq!(host.ids(), vec!["audio", "counter"]);
        host.on_event(EventKind::Go, 0.0);
        host.on_frame(&FrameInfo { dt: 0.016, screen: Screen::Menu, speed_kmh: 0.0, nitro: false, active: false });
        host.on_event(EventKind::Coin, 0.0);
        // Both plugins were notified; built-in still serialises.
        let json = host.drain_audio_json();
        assert!(json.contains("go"), "{json}");
    }
}
