//! Shared core types: configuration and scene state machine.

pub mod config;
pub mod scene;

pub use config::Settings;
pub use scene::{SceneManager, Screen};
