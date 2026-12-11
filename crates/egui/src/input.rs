//! What the keyboard and the pointer do: every event is routed from here. `deskkit::input` says which key was
//! pressed, this says what that means given what is open and focused.

use crate::{
    app::App,
    config::Keys,
    layout,
    pages::{Env, options::Keys as _, prompt::Prompt},
    player::Cmd,
    view::{Direction, Focus, Nav},
};
use deskkit::input::{self as keyboard, Pressed};
use egui::{Event, Key};
use mpdgrid_core::options::{Options, Step};

/// The arrow key that points `way`.
fn arrow(way: Direction) -> Key {
    match way {
        Direction::Up => Key::ArrowUp,
        Direction::Left => Key::ArrowLeft,
        Direction::Down => Key::ArrowDown,
        Direction::Right => Key::ArrowRight,
    }
}

/// How far the left and right arrows seek, in seconds.
const SEEK: f64 = 5.0;

/// Drops Tab, which does nothing here, before egui moves the keyboard focus between widgets with it.
pub(crate) fn drop_unused(raw: &mut egui::RawInput) {
    raw.events.retain(|e| !matches!(e, Event::Key { key: Key::Tab, .. }));
}

impl App {
    /// Whether the pointer did something this frame and may take the focus or the highlight (config: `mouse_focus`).
    pub(crate) fn pointed(&self, ui: &egui::Ui) -> bool {
        let used = |e: &Event| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. });
        self.mouse_focus && ui.input(|i| i.events.iter().any(used))
    }

    /// Focuses the page on the `left` (top) or the right (bottom), where the config puts it.
    fn focus_side(&mut self, left: bool, two_pages: bool) {
        if two_pages {
            let now_playing = layout::now_playing_first(self.wide, self.sides) == left;
            self.focus = if now_playing { Focus::NowPlaying } else { Focus::Albums };
        }
    }

    /// Moves `by` seconds through the current song.
    fn seek(&self, by: f64, env: &Env) {
        if env.playing.is_some() {
            self.backend.send(Cmd::Seek((env.elapsed.as_secs_f64() + by).max(0.0)));
        }
    }

    /// The keys of this frame. The arrow keys and, while the options or the keybinds are open, the typed keys are ours:
    /// no widget under them (the search field, say) should see them.
    pub(crate) fn input(&mut self, ui: &egui::Ui, env: &Env, two_pages: bool) {
        let events = ui.input(|i| i.events.clone());
        self.spaced = events.iter().any(|e| matches!(e, Event::Text(t) if t == " "));
        for event in &events {
            self.on_event(event, env, two_pages);
        }
        // The new playlist's name field moves its cursor with the arrows.
        let naming = self.options.as_ref().is_some_and(|o| !o.swallows_keys());
        let swallow = self.help || self.options.as_ref().is_some_and(Options::swallows_keys);
        let ours = |e: &Event| match e {
            // Plain arrows only: with Shift or Ctrl they still select and jump in a text field.
            Event::Key { key: Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight, modifiers, .. } => {
                modifiers.is_none() && !naming
            }
            Event::Text(_) => swallow,
            Event::Key { key, .. } => swallow && *key != Key::Escape,
            _ => false,
        };
        ui.input_mut(|i| i.events.retain(|e| !ours(e)));
    }

    /// Hands an event to the page with the focus: its search, sort and options keys.
    fn page_handle(&mut self, event: &Event, env: &Env, two_pages: bool) {
        if self.on_albums(two_pages) {
            self.albums.handle(event, &self.keys);
        } else {
            self.np.handle(event, &self.keys, env.queue, env.playing, &self.backend);
        }
    }

    /// The keys that act on playback from anywhere but a text field: next, previous, seek and Space. Returns whether
    /// `event` was one of them.
    fn playback(&self, event: &Event, env: &Env) -> bool {
        if self.keys.next.pressed(event) {
            self.backend.send(Cmd::Next);
        } else if self.keys.previous.pressed(event) {
            self.backend.send(Cmd::Prev);
        } else if keyboard::plain(event, Key::ArrowLeft) {
            self.seek(-SEEK, env);
        } else if keyboard::plain(event, Key::ArrowRight) {
            self.seek(SEEK, env);
        } else if keyboard::plain(event, Key::Space) && self.spaced {
            // Holding Space does not keep toggling.
            if !matches!(event, Event::Key { repeat: true, .. }) {
                self.backend.send(Cmd::Toggle);
            }
        } else {
            return false;
        }
        true
    }

    /// One key event. An open keybinds list takes the keyboard, then open options; the search field takes the
    /// letters; otherwise the keys move, switch the view, play and pause, or go to the page's search and sort.
    fn on_event(&mut self, event: &Event, env: &Env, two_pages: bool) {
        let k = &self.keys;
        let pressed = |key: Key| keyboard::plain(event, key);
        // The panes that take over the keyboard come first.
        if self.help {
            if k.help.pressed(event) || pressed(Key::Escape) {
                self.help = false;
            } else {
                self.playback(event, env);
            }
            return;
        }
        if let Some(options) = &self.options
            && options.swallows_keys()
            && !options.takes(event)
            && self.playback(event, env)
        {
            return;
        }
        let k = &self.keys;
        if let Some(options) = &mut self.options {
            match options.handle(event, &k.options, env.playlists) {
                Step::Stay => {}
                Step::Close => self.options = None,
                Step::Do(action) => self.run_option(action, env.albums),
            }
            return;
        }
        // Is a prompt open on the focused page, and is it the one that takes typing?
        let (prompting, takes_text) = {
            let p = self.prompt(two_pages);
            (p.prompting(), p.takes_text())
        };
        let movement = movement(&self.keys, event, prompting, takes_text);
        let k = &self.keys;
        if let Some(nav) = movement {
            // A move key brings a highlight back first. Enter then only does that, and so does any move in the queue,
            // where the highlight comes back on the playing song.
            if self.ensure_item(two_pages, env.playing) && (nav == Nav::Enter || !self.on_albums(two_pages)) {
                return;
            }
            // The sort list takes letters only.
            if !(prompting && !takes_text) {
                self.prompt(two_pages).nav(nav);
            }
        } else if !prompting && k.view.pressed(event) {
            self.view = self.view.toggled();
        } else if !prompting && k.help.pressed(event) {
            self.help = true;
        } else if !prompting && k.options.pressed(event) {
            // The highlighted item's options, or the playing one's when nothing is highlighted.
            self.prompt(two_pages).ask_options();
        } else if !prompting && let Some((way, _)) = k.focus().into_iter().find(|(_, bind)| bind.pressed(event)) {
            // Side by side or stacked, any direction leads somewhere: back to the first page or on to the second.
            self.focus_side(way.is_backward(), two_pages);
        } else if !takes_text && !(prompting && keyboard::typed(event).is_some()) && self.playback(event, env) {
        } else if pressed(Key::Escape) && self.prompt(two_pages).idle() {
            self.prompt(two_pages).item = false;
        } else {
            self.page_handle(event, env, two_pages);
            // The search needs a highlight: Enter plays it.
            if self.prompt(two_pages).takes_text() {
                self.ensure_item(two_pages, env.playing);
            }
        }
    }

    /// The prompt of the page that has the keyboard.
    fn prompt(&mut self, two_pages: bool) -> &mut Prompt {
        if self.on_albums(two_pages) { &mut self.albums.prompt } else { &mut self.np.prompt }
    }

    /// The albums have the keys (the only page there is without a song).
    fn on_albums(&self, two_pages: bool) -> bool {
        !two_pages || self.focus == Focus::Albums
    }

    /// Gives the focused page a highlighted item if it has none (in Now playing, the playing song). Returns whether it
    /// had none.
    fn ensure_item(&mut self, two_pages: bool, playing: Option<usize>) -> bool {
        let prompt = self.prompt(two_pages);
        let missing = !std::mem::replace(&mut prompt.item, true);
        if missing && !self.on_albums(two_pages) {
            self.np.focus_playing(playing.unwrap_or(0));
        }
        missing
    }

    /// The pointer picks the focused page in the split view, only when it moves (or the focus keys would be undone).
    pub(crate) fn focus_under_pointer(&mut self, ui: &egui::Ui, pointed: bool, pages: [(egui::Rect, Focus); 2]) {
        // Not while a search is being typed: the letters would turn into keybinds on the other page.
        if self.prompt(true).takes_text() {
            return;
        }
        let Some(at) = ui.input(|i| i.pointer.latest_pos()).filter(|_| pointed) else { return };
        if let Some((_, page)) = pages.into_iter().find(|(rect, _)| rect.contains(at))
            && page != self.focus
        {
            self.focus = page;
            ui.ctx().request_repaint();
        }
    }
}

/// The move a key stands for: up, down or Enter, or one of the configured letters (while no letters are being typed
/// into a prompt). The left and right arrows move only while typing in the search field; otherwise they seek.
fn movement(k: &Keys, event: &Event, prompting: bool, typing: bool) -> Option<Nav> {
    if keyboard::plain(event, Key::Enter) {
        return Some(Nav::Enter);
    }
    let sideways = |way: Direction| matches!(way, Direction::Left | Direction::Right);
    let arrow =
        Direction::ALL.into_iter().find(|&way| keyboard::plain(event, arrow(way)) && (typing || !sideways(way)));
    let letter = || k.motions().into_iter().find(|(_, bind)| !prompting && bind.pressed(event)).map(|(way, _)| way);
    arrow.or_else(letter).map(Nav::Move)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_move_letters_and_arrows_move() {
        let press = |key| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let keys = Keys::default();
        for (letter, arrow) in
            [(Key::I, Key::ArrowUp), (Key::K, Key::ArrowDown), (Key::J, Key::ArrowLeft), (Key::L, Key::ArrowRight)]
        {
            let moved = movement(&keys, &press(letter), false, false);
            assert!(moved.is_some() && movement(&keys, &press(arrow), true, true) == moved);
            // While a prompt takes letters, they do not move.
            assert!(movement(&keys, &press(letter), true, true).is_none());
        }
        // Outside a text field the left and right arrows are for seeking.
        assert!(movement(&keys, &press(Key::ArrowLeft), false, false).is_none());
        assert!(movement(&keys, &press(Key::ArrowUp), false, false).is_some());
    }
}
