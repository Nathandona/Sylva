//! What the player prefers: keys, mouse, and how much the machine has to draw. Kept in a small
//! text file beside the save.

use crate::camera::{AWAY, AWAY_RANGE};
use crate::{letters, save, tips};
use bevy::{
    input::keyboard::{Key, KeyboardInput},
    platform::collections::HashMap,
    prelude::*,
    window::{MonitorSelection, PrimaryWindow, WindowMode},
};
use serde::{Deserialize, Serialize};
use sylva_sim::arms::Seed;

pub struct SettingsPlugin {
    /// Pictures are always taken with the settings of a new game.
    pub remembered: bool,
}

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        let file = self.remembered.then(|| save::file("settings.ron")).flatten();
        let mut settings = file.as_deref().map(save::read::<Settings>).unwrap_or_default().checked();
        if !self.remembered {
            settings.taught = tips::COUNT;
            (settings.drank, settings.rested) = (true, true);
        }
        app.insert_resource(settings.clone())
            .insert_resource(Slot { file, last: settings })
            .init_resource::<Labels>()
            .add_systems(PreUpdate, learn.after(bevy::input::InputSystems))
            .add_systems(PostStartup, apply)
            .add_systems(Update, (apply, keep).run_if(resource_changed::<Settings>));
    }
}

/// Everything a key can ask for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Ahead,
    Back,
    Left,
    Right,
    Run,
    Jump,
    Roll,
    Light,
    Heavy,
    Lock,
    Reach,
    Bag,
    Seed1,
    Seed2,
    Seed3,
    Seed4,
    Seed5,
    Map,
    Drink,
}

impl Do {
    #[rustfmt::skip]
    pub const ALL: [(Do, &str, KeyCode); 19] = [
        (Do::Ahead, "Walk forwards", KeyCode::KeyW), (Do::Back, "Walk backwards", KeyCode::KeyS),
        (Do::Left, "Walk left", KeyCode::KeyA), (Do::Right, "Walk right", KeyCode::KeyD),
        (Do::Run, "Run", KeyCode::ShiftLeft), (Do::Jump, "Jump", KeyCode::Space),
        (Do::Roll, "Roll", KeyCode::ControlLeft), (Do::Light, "Light attack", KeyCode::KeyJ),
        (Do::Heavy, "Heavy attack", KeyCode::KeyK), (Do::Lock, "Lock an enemy", KeyCode::Tab),
        (Do::Reach, "Open or take", KeyCode::KeyF), (Do::Bag, "Bag", KeyCode::KeyI),
        (Do::Seed1, "Frost seed", KeyCode::Digit1), (Do::Seed2, "Thorn seed", KeyCode::Digit2),
        (Do::Seed3, "Bloom seed", KeyCode::Digit3), (Do::Seed4, "Ember seed", KeyCode::Digit4),
        (Do::Seed5, "Gale seed", KeyCode::Digit5), (Do::Map, "Map", KeyCode::KeyM),
        (Do::Drink, "Drink from a flask", KeyCode::KeyX),
    ];

    pub fn plant(seed: Seed) -> Self {
        [Do::Seed1, Do::Seed2, Do::Seed3, Do::Seed4, Do::Seed5][seed as usize]
    }

    /// A second key that works for as long as nothing else needs it.
    fn spare(self) -> Option<KeyCode> {
        match self {
            Do::Roll => Some(KeyCode::KeyC),
            Do::Lock => Some(KeyCode::KeyL),
            _ => None,
        }
    }
}

/// Keys that may be chosen. The arrows turn the camera, and Escape opens the menu.
#[rustfmt::skip]
const KEYS: &[KeyCode] = {
    use KeyCode::*;
    &[
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR,
        KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6,
        Digit7, Digit8, Digit9, Space, Tab, CapsLock, ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft,
        AltRight, Enter, Backspace, Minus, Equal, BracketLeft, BracketRight, Semicolon, Quote, Backquote, Backslash,
        IntlBackslash, Comma, Period, Slash, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7,
        Numpad8, Numpad9,
    ]
};

#[derive(Resource, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// 1 is the usual speed.
    pub mouse: f32,
    /// How far the camera stands, as last left with the wheel.
    pub away: f32,
    pub flip: bool,
    pub shake: bool,
    pub shadows: bool,
    pub smooth: bool,
    pub fullscreen: bool,
    /// Boards swing and turn over. Without it they are just there.
    pub lively: bool,
    /// A small round map in a corner.
    pub round: bool,
    /// How many tips were understood. See `tips.rs`.
    pub taught: usize,
    /// The tips about flasks and rest, which come when they are of use and not in turn.
    pub drank: bool,
    pub rested: bool,
    /// Only those that were changed, by the name of the key.
    keys: Vec<(Do, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { mouse: 1.0, away: AWAY, flip: false, shake: true, shadows: true, smooth: true, fullscreen: false, lively: true, round: false, taught: 0, drank: false, rested: false, keys: Vec::new() }
    }
}

impl Settings {
    fn checked(mut self) -> Self {
        self.mouse = if self.mouse.is_finite() { self.mouse.clamp(0.2, 3.0) } else { 1.0 };
        self.away = if self.away.is_finite() { self.away.clamp(AWAY_RANGE.0, AWAY_RANGE.1) } else { AWAY };
        self.keys.retain(|(_, name)| named(name).is_some());
        self
    }

    pub fn key(&self, what: Do) -> KeyCode {
        let chosen = self.keys.iter().find(|(other, _)| *other == what).and_then(|(_, name)| named(name));
        chosen.unwrap_or_else(|| Do::ALL[what as usize].2)
    }

    /// Whoever had that key takes the old one in exchange, so nothing is left without a key.
    pub fn bind(&mut self, what: Do, key: KeyCode) -> bool {
        if !KEYS.contains(&key) {
            return false;
        }
        let old = self.key(what);
        let other = Do::ALL.iter().map(|(other, ..)| *other).find(|other| *other != what && self.key(*other) == key);
        for (who, key) in [(Some(what), key), (other, old)] {
            let Some(who) = who else { continue };
            self.keys.retain(|(other, _)| *other != who);
            if key != Do::ALL[who as usize].2 {
                self.keys.push((who, format!("{key:?}")));
            }
        }
        true
    }

    pub fn reset_keys(&mut self) {
        self.keys.clear();
    }

    fn any(&self, what: Do, down: impl Fn(KeyCode) -> bool) -> bool {
        let spare = what.spare().filter(|key| Do::ALL.iter().all(|(other, ..)| self.key(*other) != *key));
        down(self.key(what)) || spare.is_some_and(down)
    }

    pub fn pressed(&self, keys: &ButtonInput<KeyCode>, what: Do) -> bool {
        self.any(what, |key| keys.pressed(key))
    }

    pub fn just_pressed(&self, keys: &ButtonInput<KeyCode>, what: Do) -> bool {
        self.any(what, |key| keys.just_pressed(key))
    }
}

fn named(name: &str) -> Option<KeyCode> {
    KEYS.iter().copied().find(|key| format!("{key:?}") == name)
}

/// What is printed on the keys, learnt as they are pressed: W is Z on a French keyboard.
#[derive(Resource, Default)]
pub struct Labels(HashMap<KeyCode, String>);

impl Labels {
    pub fn of(&self, key: KeyCode) -> String {
        if let Some(label) = self.0.get(&key) {
            return label.clone();
        }
        let name = format!("{key:?}");
        match key {
            KeyCode::ShiftLeft => "Left Shift".into(),
            KeyCode::ShiftRight => "Right Shift".into(),
            KeyCode::ControlLeft => "Left Ctrl".into(),
            KeyCode::ControlRight => "Right Ctrl".into(),
            KeyCode::AltLeft => "Left Alt".into(),
            KeyCode::AltRight => "Right Alt".into(),
            _ => name.strip_prefix("Key").or(name.strip_prefix("Digit")).unwrap_or(&name).into(),
        }
    }
}

fn learn(mut pressed: MessageReader<KeyboardInput>, mut labels: ResMut<Labels>) {
    for input in pressed.read() {
        // The row of digits gives other signs on some keyboards, but digits are what is known there.
        let digit = format!("{:?}", input.key_code).starts_with("Digit");
        if let Key::Character(text) = &input.logical_key {
            let label = text.to_uppercase();
            if !digit && label.chars().count() == 1 && label.chars().all(letters::known) && labels.0.get(&input.key_code) != Some(&label) {
                labels.0.insert(input.key_code, label);
            }
        }
    }
}

fn apply(
    settings: Res<Settings>,
    mut suns: Query<&mut DirectionalLight>,
    mut cameras: Query<&mut Msaa, With<Camera3d>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    for mut sun in &mut suns {
        sun.shadow_maps_enabled = settings.shadows;
    }
    let smooth = if settings.smooth { Msaa::Sample4 } else { Msaa::Off };
    for mut msaa in &mut cameras {
        msaa.set_if_neq(smooth);
    }
    for mut window in &mut windows {
        let mode = if settings.fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
        if window.mode != mode {
            window.mode = mode;
        }
    }
}

#[derive(Resource)]
struct Slot {
    file: Option<std::path::PathBuf>,
    last: Settings,
}

fn keep(settings: Res<Settings>, mut slot: ResMut<Slot>) {
    if slot.last == *settings {
        return;
    }
    slot.last = settings.clone();
    if let Some(file) = &slot.file
        && let Err(error) = save::write(file, &*settings)
    {
        warn!("could not save to {}: {error}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_trade_places() {
        assert!(Do::ALL.iter().enumerate().all(|(i, (what, ..))| *what as usize == i));
        let mut settings = Settings::default();
        assert!(settings.bind(Do::Reach, KeyCode::KeyI));
        assert_eq!((settings.key(Do::Reach), settings.key(Do::Bag)), (KeyCode::KeyI, KeyCode::KeyF));
        assert!(!settings.bind(Do::Reach, KeyCode::Escape));
        let text = ron::to_string(&settings).unwrap();
        assert_eq!(ron::from_str::<Settings>(&text).unwrap().checked(), settings);
        assert!(settings.bind(Do::Bag, KeyCode::KeyI));
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn a_spare_key_gives_way() {
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        let mut settings = Settings::default();
        assert!(settings.pressed(&keys, Do::Roll));
        settings.bind(Do::Bag, KeyCode::KeyC);
        assert!(!settings.pressed(&keys, Do::Roll) && settings.pressed(&keys, Do::Bag));
    }
}
