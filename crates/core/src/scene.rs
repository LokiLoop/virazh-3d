//! Explicit scene state machine: Menu, Race, Paused, Finish.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Race,
    Paused,
    Finish,
}

#[derive(Clone, Debug)]
pub struct SceneManager {
    screen: Screen,
}

impl Default for SceneManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneManager {
    pub fn new() -> Self {
        Self { screen: Screen::Menu }
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn menu(&self) -> bool {
        self.screen == Screen::Menu
    }

    /// Race is running (not paused, not finished).
    pub fn race_live(&self) -> bool {
        self.screen == Screen::Race
    }

    pub fn paused(&self) -> bool {
        self.screen == Screen::Paused
    }

    pub fn finished(&self) -> bool {
        self.screen == Screen::Finish
    }

    /// Any in-race screen (race, pause overlay, finish overlay).
    pub fn in_race(&self) -> bool {
        !self.menu()
    }

    pub fn enter_menu(&mut self) {
        self.screen = Screen::Menu;
    }

    pub fn start_race(&mut self) {
        self.screen = Screen::Race;
    }

    pub fn pause(&mut self) {
        if self.screen == Screen::Race {
            self.screen = Screen::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.screen == Screen::Paused {
            self.screen = Screen::Race;
        }
    }

    pub fn finish(&mut self) {
        if self.screen == Screen::Race {
            self.screen = Screen::Finish;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle() {
        let mut s = SceneManager::new();
        assert!(s.menu() && !s.in_race());
        s.start_race();
        assert!(s.race_live() && s.in_race());
        s.pause();
        assert!(s.paused() && !s.race_live() && s.in_race());
        s.pause();
        assert!(s.paused());
        s.resume();
        assert!(s.race_live());
        s.finish();
        assert!(s.finished() && !s.race_live() && s.in_race());
        s.pause();
        assert!(s.finished());
        s.resume();
        assert!(s.finished());
        s.start_race();
        assert!(s.race_live());
        s.enter_menu();
        assert!(s.menu() && !s.in_race());
        s.resume();
        s.finish();
        assert!(s.menu());
    }
}
