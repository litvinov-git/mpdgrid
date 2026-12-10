//! Keybinds on any keyboard layout. Binds are matched against egui's key events, not against the typed text: egui names
//! a key by the layout's character when it knows it and by the key's position (US layout) otherwise, so `f` is still
//! found on a Russian layout, and stays where the letter is on Dvorak or AZERTY.

use egui::{Event, Key, Modifiers};

/// The egui key a configured character stands for. `None` for a character egui has no key for.
pub fn key(bind: &str) -> Option<Key> {
    Key::from_name(&bind.to_uppercase())
}

/// A key press that types something (not a Ctrl or Alt shortcut): the key, its position and the modifiers.
fn press(event: &Event) -> Option<(Key, Option<Key>, Modifiers)> {
    match event {
        Event::Key { key, physical_key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.alt => {
            Some((*key, *physical_key, *modifiers))
        }
        _ => None,
    }
}

/// Whether `event` presses the key of the configured character `bind`. A letter's case is its Shift.
pub fn bound(event: &Event, bind: &str) -> bool {
    let (Some(want), Some((got, at, modifiers))) = (key(bind), press(event)) else { return false };
    // Layouts such as the Russian one type a comma with Shift and the `/` key, which would hide the `?` there.
    let question = want == Key::Questionmark && at == Some(Key::Slash) && modifiers.shift;
    let case = !bind.chars().all(char::is_alphabetic) || modifiers.shift == bind.chars().all(char::is_uppercase);
    question || (got == want && case)
}

/// The Latin letter or digit a key press stands for, in lower case: the letters of the sort list and the options.
pub fn typed(event: &Event) -> Option<char> {
    let name = press(event)?.0.name();
    let mut chars = name.chars();
    let c = chars.next().filter(|c| chars.next().is_none() && c.is_ascii_alphanumeric())?;
    Some(c.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key press as egui-winit reports it: the key, the position, and whether Shift is held.
    fn pressed(key: Key, at: Key, shift: bool) -> Event {
        let modifiers = Modifiers { shift, ..Modifiers::NONE };
        Event::Key { key, physical_key: Some(at), pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn the_default_binds_are_all_keys() {
        for bind in ["f", "s", "?", "v", ";", "i", "k", "j", "l", "/", "1"] {
            assert!(key(bind).is_some(), "{bind}");
        }
        assert!(key("ф").is_none());
    }

    #[test]
    fn binds_follow_the_layouts_latin_letter_or_the_position() {
        // A Latin layout that has moved `f` elsewhere.
        assert!(bound(&pressed(Key::F, Key::Y, false), "f"));
        assert!(!bound(&pressed(Key::U, Key::F, false), "f"));
        assert!(!bound(&pressed(Key::F, Key::F, true), "f"));
        assert!(bound(&pressed(Key::F, Key::F, true), "F"));
    }

    #[test]
    fn question_mark_works_where_shift_slash_types_a_comma() {
        assert!(bound(&pressed(Key::Questionmark, Key::Slash, true), "?"));
        assert!(bound(&pressed(Key::Comma, Key::Slash, true), "?"));
        assert!(!bound(&pressed(Key::Slash, Key::Slash, false), "?"));
    }

    #[test]
    fn typed_gives_letters_and_digits_only() {
        assert_eq!(typed(&pressed(Key::A, Key::A, true)), Some('a'));
        assert_eq!(typed(&pressed(Key::Num3, Key::Num3, false)), Some('3'));
        assert_eq!(typed(&pressed(Key::Semicolon, Key::Semicolon, false)), None);
        assert_eq!(typed(&pressed(Key::Escape, Key::Escape, false)), None);
    }
}
