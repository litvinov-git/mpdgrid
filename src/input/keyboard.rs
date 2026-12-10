//! Keys and keybinds. Everything is matched against egui's key events, not against the typed text: egui names a key by
//! the layout's character when it knows it and by the key's position (US layout) otherwise, so `f` is still found on a
//! Russian layout. Modifiers are matched too: a press with Ctrl, Alt or Shift that no bind asks for is left alone.

use egui::{Event, Key, Modifiers};
use serde::Deserialize;

/// A configured key, alone or with modifiers: `f`, `ctrl+f`, `alt+shift+enter`.
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    /// `None` for a symbol or digit written without Shift: some layouts need Shift to type it, others don't.
    pub shift: Option<bool>,
}

impl std::str::FromStr for Bind {
    type Err = String;

    /// Modifiers and a key joined by `+`. The key is a character or one of egui's key names (`Enter`, `F1`).
    fn from_str(text: &str) -> Result<Self, String> {
        // `+` is a key too: `+`, `ctrl++`.
        let (modifiers, name) = match text.strip_suffix('+') {
            Some(rest) if rest.is_empty() || rest.ends_with('+') => (rest.strip_suffix('+').unwrap_or(rest), "+"),
            _ => text.rsplit_once('+').unwrap_or(("", text)),
        };
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        for modifier in modifiers.split('+').filter(|m| !m.is_empty()) {
            match modifier.to_lowercase().as_str() {
                "ctrl" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                _ => return Err(format!("{text:?}: the modifiers are ctrl, alt and shift")),
            }
        }
        let mut chars = name.chars();
        let single = chars.next().filter(|_| chars.next().is_none());
        let mut capitalized = name.to_string();
        if let Some(first) = capitalized.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let key = Key::from_name(name).or_else(|| Key::from_name(&capitalized));
        let key =
            key.ok_or_else(|| format!("{text:?}: no such key (Latin letters, digits, punctuation, Enter, F1...)"))?;
        // A capital letter on its own means Shift; after a modifier its case says nothing.
        shift |= modifiers.is_empty() && single.is_some_and(char::is_uppercase);
        let symbol = single.is_some_and(|c| !c.is_alphabetic());
        Ok(Self { key, ctrl, alt, shift: (shift || !symbol).then_some(shift) })
    }
}

impl TryFrom<String> for Bind {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
    }
}

impl<'de> Deserialize<'de> for Bind {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from)?.try_into().map_err(serde::de::Error::custom)
    }
}

impl Bind {
    /// The same key with Shift.
    pub fn shifted(&self) -> Self {
        Self { shift: Some(true), ..self.clone() }
    }

    /// The bind as shown to the user: `F`, `Ctrl + F`.
    pub fn label(&self) -> String {
        let modifiers = [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift == Some(true), "Shift")];
        let held = modifiers.into_iter().filter(|(held, _)| *held).map(|(_, name)| name);
        held.chain([self.key.symbol_or_name()]).collect::<Vec<_>>().join(" + ")
    }

    /// Whether `event` presses this key with exactly these modifiers.
    pub fn pressed(&self, event: &Event) -> bool {
        let Some((key, at, held)) = press(event) else { return false };
        // Layouts such as the Russian one type a comma with Shift and the `/` key, which would hide the `?` there.
        let question = self.key == Key::Questionmark && at == Some(Key::Slash) && held.shift;
        (key == self.key || question)
            && (held.command || held.ctrl) == self.ctrl
            && held.alt == self.alt
            && self.shift.is_none_or(|shift| shift == held.shift)
    }
}

/// A key going down: the key, its position and the modifiers held.
fn press(event: &Event) -> Option<(Key, Option<Key>, Modifiers)> {
    match event {
        Event::Key { key, physical_key, pressed: true, modifiers, .. } => Some((*key, *physical_key, *modifiers)),
        _ => None,
    }
}

/// Whether `event` presses the fixed key `key` with no modifier at all.
pub fn plain(event: &Event, key: Key) -> bool {
    press(event).is_some_and(|(got, _, held)| got == key && held.is_none())
}

/// The Latin letter or digit pressed, in lower case: the letters of the sort list and the options. Shift is allowed
/// with a digit only (some layouts need it), Ctrl and Alt never.
pub fn typed(event: &Event) -> Option<char> {
    let (key, _, held) = press(event)?;
    let mut chars = key.name().chars();
    let c = chars.next().filter(|c| chars.next().is_none() && c.is_ascii_alphanumeric())?;
    let modified = held.ctrl || held.command || held.alt || (held.shift && c.is_alphabetic());
    (!modified).then(|| c.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key press as egui-winit reports it: the key, the position, and the modifiers held.
    fn pressed(key: Key, at: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: Some(at), pressed: true, repeat: false, modifiers }
    }

    fn bind(text: &str) -> Bind {
        text.parse().unwrap()
    }

    #[test]
    fn parses_keys_and_combos() {
        for text in ["f", "?", ";", "/", "+", "ctrl++", "ctrl+f", "Alt+Shift+Enter", "f1", "space"] {
            assert!(text.parse::<Bind>().is_ok(), "{text}");
        }
        for text in ["", "ff", "ф", "super+f", "ctrl+"] {
            assert!(text.parse::<Bind>().is_err(), "{text}");
        }
        assert_eq!(bind("F"), bind("shift+f"));
        assert_eq!(bind("ctrl+F"), bind("ctrl+f"));
        assert_eq!(bind("ctrl+shift+f").label(), "Ctrl + Shift + F");
    }

    #[test]
    fn modifiers_must_be_exactly_those_of_the_bind() {
        let f = |modifiers| pressed(Key::F, Key::F, modifiers);
        assert!(bind("f").pressed(&f(Modifiers::NONE)));
        for held in [Modifiers::COMMAND, Modifiers::ALT, Modifiers::SHIFT] {
            assert!(!bind("f").pressed(&f(held)));
        }
        assert!(bind("ctrl+f").pressed(&f(Modifiers::COMMAND)));
        assert!(!bind("ctrl+f").pressed(&f(Modifiers::NONE)));
        assert!(!plain(&pressed(Key::Space, Key::Space, Modifiers::COMMAND), Key::Space));
    }

    #[test]
    fn binds_follow_the_layouts_latin_letter_or_the_position() {
        // A Latin layout that has moved `f` elsewhere.
        assert!(bind("f").pressed(&pressed(Key::F, Key::Y, Modifiers::NONE)));
        assert!(!bind("f").pressed(&pressed(Key::U, Key::F, Modifiers::NONE)));
    }

    #[test]
    fn question_mark_works_where_shift_slash_types_a_comma() {
        assert!(bind("?").pressed(&pressed(Key::Questionmark, Key::Slash, Modifiers::SHIFT)));
        assert!(bind("?").pressed(&pressed(Key::Comma, Key::Slash, Modifiers::SHIFT)));
        assert!(!bind("?").pressed(&pressed(Key::Slash, Key::Slash, Modifiers::NONE)));
    }

    #[test]
    fn typed_gives_letters_and_digits_only() {
        assert_eq!(typed(&pressed(Key::A, Key::A, Modifiers::NONE)), Some('a'));
        assert_eq!(typed(&pressed(Key::A, Key::A, Modifiers::COMMAND)), None);
        assert_eq!(typed(&pressed(Key::Num3, Key::Num3, Modifiers::SHIFT)), Some('3'));
        assert_eq!(typed(&pressed(Key::Semicolon, Key::Semicolon, Modifiers::NONE)), None);
    }
}
