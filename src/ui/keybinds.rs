//! Keyboard shortcuts: the actions that can be bound, their defaults, and matching key presses.
//! Custom bindings are kept in `keybinds.json` in the data folder.

use eframe::egui::{self, Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Action {
    PlayPause,
    Next,
    Previous,
    SeekForward,
    SeekBack,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,
    Repeat,
    Like,
    Search,
    Back,
    Forward,
    ToggleSidebar,
    ToggleQueue,
    Lyrics,
    NowPlaying,
    Fullscreen,
    Settings,
    Queue,
    History,
}

impl Action {
    pub const ALL: [Action; 22] = [
        Action::PlayPause,
        Action::Next,
        Action::Previous,
        Action::SeekForward,
        Action::SeekBack,
        Action::VolumeUp,
        Action::VolumeDown,
        Action::Mute,
        Action::Shuffle,
        Action::Repeat,
        Action::Like,
        Action::Search,
        Action::Back,
        Action::Forward,
        Action::ToggleSidebar,
        Action::ToggleQueue,
        Action::Queue,
        Action::History,
        Action::Lyrics,
        Action::NowPlaying,
        Action::Fullscreen,
        Action::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::PlayPause => "Play / pause",
            Action::Next => "Next track",
            Action::Previous => "Previous track",
            Action::SeekForward => "Skip forward 10 seconds",
            Action::SeekBack => "Skip back 10 seconds",
            Action::VolumeUp => "Volume up",
            Action::VolumeDown => "Volume down",
            Action::Mute => "Mute / unmute",
            Action::Shuffle => "Shuffle on / off",
            Action::Repeat => "Repeat: off, all, one",
            Action::Like => "Like / unlike the current song",
            Action::Search => "Search",
            Action::Back => "Go back",
            Action::Forward => "Go forward",
            Action::ToggleSidebar => "Collapse / expand the sidebar",
            Action::ToggleQueue => "Show / hide up next",
            Action::Lyrics => "Lyrics",
            Action::NowPlaying => "Full-screen player",
            Action::Fullscreen => "Full screen",
            Action::Settings => "Settings",
            Action::Queue => "Queue",
            Action::History => "Recently played",
        }
    }

    /// Which group the action is listed under in Settings.
    pub fn group(self) -> &'static str {
        match self {
            Action::PlayPause
            | Action::Next
            | Action::Previous
            | Action::SeekForward
            | Action::SeekBack
            | Action::Shuffle
            | Action::Repeat
            | Action::Like => "Playback",
            Action::VolumeUp | Action::VolumeDown | Action::Mute => "Volume",
            _ => "Navigation",
        }
    }

    /// Holding the keys repeats the action (for stepping volume or position).
    pub fn repeats(self) -> bool {
        matches!(self, Action::SeekForward | Action::SeekBack | Action::VolumeUp | Action::VolumeDown)
    }

    fn default_binding(self) -> Option<Binding> {
        let (ctrl, shift, alt) = (Binding::ctrl, Binding::shift, Binding::alt);
        Some(match self {
            Action::PlayPause => Binding::plain(Key::Space),
            Action::Next => ctrl(Key::ArrowRight),
            Action::Previous => ctrl(Key::ArrowLeft),
            Action::SeekForward => shift(Key::ArrowRight),
            Action::SeekBack => shift(Key::ArrowLeft),
            Action::VolumeUp => ctrl(Key::ArrowUp),
            Action::VolumeDown => ctrl(Key::ArrowDown),
            Action::Mute => Binding::plain(Key::M),
            Action::Shuffle => ctrl(Key::S),
            Action::Repeat => ctrl(Key::R),
            Action::Like => ctrl(Key::L),
            Action::Search => ctrl(Key::K),
            Action::Back => alt(Key::ArrowLeft),
            Action::Forward => alt(Key::ArrowRight),
            Action::ToggleSidebar => ctrl(Key::B),
            Action::ToggleQueue => ctrl(Key::J),
            Action::Lyrics => ctrl(Key::Y),
            Action::NowPlaying => ctrl(Key::F),
            Action::Fullscreen => Binding::plain(Key::F11),
            Action::Settings => ctrl(Key::Comma),
            Action::Queue => Binding { shift: true, ..ctrl(Key::J) },
            Action::History => ctrl(Key::H),
        })
    }
}

/// A key with its modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl Binding {
    fn plain(key: Key) -> Self {
        Self { ctrl: false, shift: false, alt: false, key }
    }
    fn ctrl(key: Key) -> Self {
        Self { ctrl: true, ..Self::plain(key) }
    }
    fn shift(key: Key) -> Self {
        Self { shift: true, ..Self::plain(key) }
    }
    fn alt(key: Key) -> Self {
        Self { alt: true, ..Self::plain(key) }
    }

    pub fn from_event(key: Key, m: Modifiers) -> Self {
        Self { ctrl: m.ctrl || m.command, shift: m.shift, alt: m.alt, key }
    }

    /// Without Ctrl or Alt the keys would also type text, so the shortcut only works while no
    /// text field has focus.
    pub fn types_text(&self) -> bool {
        !self.ctrl
            && !self.alt
            && !matches!(
                self.key,
                Key::F1
                    | Key::F2
                    | Key::F3
                    | Key::F4
                    | Key::F5
                    | Key::F6
                    | Key::F7
                    | Key::F8
                    | Key::F9
                    | Key::F10
                    | Key::F11
                    | Key::F12
                    | Key::Escape
            )
    }

    /// The keys as they're written in the menus, e.g. "Ctrl+Shift+K".
    pub fn text(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(key_text(self.key));
        parts.join("+")
    }

    fn parse(s: &str) -> Option<Self> {
        let mut b = Binding::plain(Key::Space);
        let mut key = None;
        for p in s.split('+') {
            match p {
                "Ctrl" => b.ctrl = true,
                "Alt" => b.alt = true,
                "Shift" => b.shift = true,
                other => key = Key::from_name(other).or_else(|| text_key(other)),
            }
        }
        b.key = key?;
        Some(b)
    }

    /// The form stored in keybinds.json.
    fn store(&self) -> String {
        let mut s = self.text();
        // Keys shown as symbols are stored by name so they read back.
        if let Some(sym) = s.rsplit('+').next().filter(|k| text_key(k).is_some()) {
            let len = s.len() - sym.len();
            s.truncate(len);
            s.push_str(self.key.name());
        }
        s
    }
}

fn key_text(k: Key) -> &'static str {
    match k {
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Slash => "/",
        Key::Minus => "-",
        Key::Equals => "=",
        Key::Semicolon => ";",
        Key::Backslash => "\\",
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Backtick => "`",
        Key::Quote => "'",
        other => other.name(),
    }
}

fn text_key(s: &str) -> Option<Key> {
    [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::Comma,
        Key::Period,
        Key::Slash,
        Key::Minus,
        Key::Equals,
        Key::Semicolon,
        Key::Backslash,
        Key::OpenBracket,
        Key::CloseBracket,
        Key::Backtick,
        Key::Quote,
    ]
    .into_iter()
    .find(|k| key_text(*k) == s)
}

/// The bindings in use: the defaults, with the user's changes on top.
#[derive(Clone, Debug, PartialEq)]
pub struct Keybinds {
    map: BTreeMap<Action, Option<Binding>>,
}

/// keybinds.json: only what differs from the defaults ("" = unbound).
#[derive(Default, Serialize, Deserialize)]
struct Stored(BTreeMap<Action, String>);

impl Default for Keybinds {
    fn default() -> Self {
        Self { map: Action::ALL.iter().map(|a| (*a, a.default_binding())).collect() }
    }
}

impl Keybinds {
    fn path() -> std::path::PathBuf {
        crate::config::data_dir().join("keybinds.json")
    }

    pub fn load() -> Self {
        let mut k = Self::default();
        let stored: Stored =
            std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        for (a, s) in stored.0 {
            k.map.insert(a, if s.is_empty() { None } else { Binding::parse(&s).or(a.default_binding()) });
        }
        k
    }

    pub fn save(&self) {
        let defaults = Self::default();
        let changed: BTreeMap<Action, String> = self
            .map
            .iter()
            .filter(|(a, b)| defaults.map.get(a) != Some(b))
            .map(|(a, b)| (*a, b.map(|b| b.store()).unwrap_or_default()))
            .collect();
        let _ = std::fs::create_dir_all(crate::config::data_dir());
        if let Ok(s) = serde_json::to_string_pretty(&Stored(changed)) {
            let _ = std::fs::write(Self::path(), s);
        }
    }

    pub fn get(&self, a: Action) -> Option<Binding> {
        self.map.get(&a).copied().flatten()
    }

    pub fn is_default(&self, a: Action) -> bool {
        self.get(a) == a.default_binding()
    }

    pub fn all_default(&self) -> bool {
        *self == Self::default()
    }

    /// Bind `a` to `b`. Another action that had `b` loses it; that action is returned.
    pub fn set(&mut self, a: Action, b: Option<Binding>) -> Option<Action> {
        let mut taken = None;
        if let Some(b) = b {
            for (other, ob) in self.map.iter_mut() {
                if *other != a && *ob == Some(b) {
                    *ob = None;
                    taken = Some(*other);
                }
            }
        }
        self.map.insert(a, b);
        taken
    }

    pub fn reset(&mut self, a: Action) -> Option<Action> {
        self.set(a, a.default_binding())
    }

    /// Actions whose keys were pressed this frame. `typing` is true while a text field has focus.
    pub fn pressed(&self, input: &egui::InputState, typing: bool) -> Vec<Action> {
        let mut out = Vec::new();
        for e in &input.events {
            let egui::Event::Key { key, pressed: true, repeat, modifiers, .. } = e else { continue };
            let hit = Binding::from_event(*key, *modifiers);
            for (a, b) in &self.map {
                if *b == Some(hit) && (!*repeat || a.repeats()) && !(typing && hit.types_text()) {
                    out.push(*a);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_survive_a_save_round_trip() {
        for b in [
            Binding::ctrl(Key::Comma),
            Binding { ctrl: true, shift: true, alt: false, key: Key::ArrowUp },
            Binding::plain(Key::Space),
            Binding::alt(Key::F5),
        ] {
            assert_eq!(Binding::parse(&b.store()), Some(b), "{}", b.store());
        }
        assert_eq!(Binding::ctrl(Key::ArrowRight).text(), "Ctrl+→");
    }

    #[test]
    fn a_key_moves_from_one_action_to_another() {
        let mut k = Keybinds::default();
        let space = Binding::plain(Key::Space);
        assert_eq!(k.set(Action::Mute, Some(space)), Some(Action::PlayPause));
        assert_eq!(k.get(Action::PlayPause), None);
        assert_eq!(k.get(Action::Mute), Some(space));
        assert!(!k.all_default());
        k.reset(Action::PlayPause);
        assert_eq!(k.get(Action::Mute), None, "resetting takes the key back");
    }

    #[test]
    fn defaults_are_unique() {
        let k = Keybinds::default();
        let mut seen = std::collections::HashSet::new();
        for a in Action::ALL {
            if let Some(b) = k.get(a) {
                assert!(seen.insert(b.text()), "{} is bound twice", b.text());
            }
        }
    }
}
