//! A configured key as plain data, for every toolkit: `f`, `ctrl+f`, `alt+shift+enter`. A UI matches its own key events
//! against it (a key is a lower-case character or one of `NAMED`).

use serde::Deserialize;

/// The keys that have a name instead of a character.
pub const NAMED: [&str; 21] = [
    "enter",
    "escape",
    "tab",
    "space",
    "up",
    "down",
    "left",
    "right",
    "backspace",
    "delete",
    "home",
    "end",
    "pageup",
    "pagedown",
    "insert",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
];

/// Other spellings of the same keys and symbols, as (spelling, key).
const ALIASES: [(&str, &str); 9] = [
    ("esc", "escape"),
    ("return", "enter"),
    ("arrowup", "up"),
    ("arrowdown", "down"),
    ("arrowleft", "left"),
    ("arrowright", "right"),
    ("plus", "+"),
    ("minus", "-"),
    ("equals", "="),
];

/// A configured key, alone or with modifiers.
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    /// A character (lower case) or one of `NAMED`.
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    /// `None` for a symbol or digit written without Shift: some layouts need Shift to type it, others don't.
    pub shift: Option<bool>,
}

impl std::str::FromStr for Bind {
    type Err = String;

    /// Modifiers and a key joined by `+`. The key is a Latin character or a name (`Enter`, `F1`).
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
        let single = chars.next().filter(|c| c.is_ascii_graphic() && chars.next().is_none());
        let lower = name.to_lowercase();
        let named = ALIASES.iter().find(|(spelling, _)| *spelling == lower).map_or(lower.as_str(), |(_, key)| key);
        let key = match single {
            Some(c) => c.to_ascii_lowercase().to_string(),
            None if NAMED.contains(&named) => named.to_string(),
            None if named.len() == 1 => named.to_string(),
            None => return Err(format!("{text:?}: no such key (Latin letters, digits, punctuation, Enter, F1...)")),
        };
        // A capital letter on its own means Shift; after a modifier its case says nothing.
        shift |= modifiers.is_empty() && single.is_some_and(|c| c.is_ascii_uppercase());
        let symbol = single.is_some_and(|c| !c.is_ascii_alphabetic());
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
        let held = modifiers.into_iter().filter(|(held, _)| *held).map(|(_, name)| name.to_string());
        let mut key = self.key.to_uppercase();
        if key.len() > 1 {
            key = key[..1].to_string() + &self.key[1..];
        }
        held.chain([key]).collect::<Vec<_>>().join(" + ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(text: &str) -> Bind {
        text.parse().unwrap()
    }

    #[test]
    fn parses_keys_and_combos() {
        for text in ["f", "?", ";", "/", "+", "ctrl++", "ctrl+f", "Alt+Shift+Enter", "f1", "space", "ctrl+plus"] {
            assert!(text.parse::<Bind>().is_ok(), "{text}");
        }
        for text in ["", "ff", "ф", "super+f", "ctrl+"] {
            assert!(text.parse::<Bind>().is_err(), "{text}");
        }
        assert_eq!(bind("F"), bind("shift+f"));
        assert_eq!(bind("ctrl+F"), bind("ctrl+f"));
        assert_eq!(bind("ctrl+shift+f").label(), "Ctrl + Shift + F");
        assert_eq!(bind("up"), bind("ArrowUp"));
        assert_eq!(bind("alt+enter").label(), "Alt + Enter");
    }

    #[test]
    fn a_symbol_without_shift_leaves_shift_open() {
        assert_eq!(bind("?").shift, None);
        assert_eq!(bind("f").shift, Some(false));
        assert_eq!(bind("?").shifted().shift, Some(true));
    }
}
