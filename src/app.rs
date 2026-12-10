use crate::{
    backend::{self, Backend},
    config::{Config, Keys},
    covers::Covers,
    keyboard,
    layout::{self, Sides},
    library::Album,
    pages::{
        Env, albums, help, now_playing,
        options::{self, Options, Step},
        prompt::Prompt,
    },
    playbar,
    player::{Cmd, Track},
    state::{self, State},
    view::{Focus, Nav, View},
};
use egui::{Event, Key};

/// How far the left and right arrows seek, in seconds.
const SEEK: f64 = 5.0;

/// The application: the player connection, the two pages, the options pane and everything the keys and the layout
/// depend on (the focus, the view, the keybinds).
pub struct App {
    backend: Backend,
    covers: Covers,
    /// Split (both pages) or single (the focused page alone); remembered between runs.
    view: View,
    /// The page the keys act on, always one of the two; the focus keys or the pointer moving over a page switch it, and in the
    /// single view it is the page shown. Whether it has a highlighted item is the page's own (`Prompt::item`).
    focus: Focus,
    /// This frame typed a space. A layout switch on Space (Super+Space, say) presses the key but types nothing.
    spaced: bool,
    /// The window was wider than tall when last drawn: the pages sit side by side.
    wide: bool,
    albums: albums::State,
    np: now_playing::State,
    /// The options of an item, open: they take the place of Now playing.
    options: Option<Options>,
    keys: Keys,
    /// The keybinds list is open: it takes Now playing's place, like the options.
    help: bool,
    playbar: playbar::State,
    now_playing_scale: f32,
    /// The pointer focuses the panel and highlights the item it moves over (config).
    mouse_focus: bool,
    /// The sides Now playing takes in the split view (config).
    sides: Sides,
    /// What is saved between runs: the view, and the last scale when the config sets none.
    state: State,
    remember_zoom: bool,
    zoom: f32,
    /// Wheel and touchpad scrolling that feels like the platform's.
    scrolling: fastframe_scroll::Scrolling,
}

impl App {
    /// Builds the app from the config and the saved state. `zoom` is the UI scale the window already uses.
    pub fn new(backend: Backend, cfg: &Config, state: State, zoom: f32) -> Self {
        Self {
            backend,
            covers: Covers::new(backend::art(cfg)),
            view: state.view.unwrap_or(View::Split),
            focus: Focus::Albums,
            spaced: false,
            wide: true,
            albums: Default::default(),
            np: Default::default(),
            options: None,
            keys: cfg.keys.clone(),
            help: false,
            playbar: Default::default(),
            now_playing_scale: cfg.now_playing_scale,
            mouse_focus: cfg.mouse_focus,
            sides: Sides { right: cfg.now_playing_right, bottom: cfg.now_playing_bottom },
            state,
            remember_zoom: cfg.ui_scale.is_none(),
            zoom,
            scrolling: Default::default(),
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

    /// Carries out what was chosen in the open options and closes them.
    fn run_option(&mut self, action: options::Action, albums: &[Album]) {
        if let Some(options) = self.options.take() {
            action.run(&options.target, albums, &self.backend);
        }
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
        } else if !prompting && k.focus_left.pressed(event) {
            self.focus_side(true, two_pages);
        } else if !prompting && k.focus_right.pressed(event) {
            self.focus_side(false, two_pages);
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
}

impl eframe::App for App {
    /// Tab does nothing here; kept from egui, which would move the keyboard focus between widgets with it.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.retain(|e| !matches!(e, Event::Key { key: Key::Tab, .. }));
    }

    /// One frame: read the player, move the focus, handle the keys, draw the playbar and the pages, then act on what
    /// the options chose.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // First thing in the frame, before any scroll area reads the input.
        self.scrolling.apply(ui.ctx());
        self.remember_zoom(ui.ctx());

        let (albums, queue, status, error, playlists) = {
            let s = self.backend.shared.lock().unwrap();
            (s.albums.clone(), s.queue.clone(), s.status.clone(), s.error.clone(), s.playlists.clone())
        };
        let playing = status.as_ref().and_then(|s| s.song);
        let current = playing.and_then(|p| queue.get(p));
        let two_pages = current.is_some();
        // Without a song there is only the album grid.
        if !two_pages {
            self.focus = Focus::Albums;
        }

        // Only a pointer that did something this frame may take the focus or the highlight.
        let used = |e: &Event| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. });
        let pointed = self.mouse_focus && ui.input(|i| i.events.iter().any(used));
        let env = Env {
            pointed,
            albums: &albums,
            queue: &queue,
            playlists: &playlists,
            playing,
            elapsed: status.as_ref().map_or_else(Default::default, |s| s.elapsed),
            np_scale: self.now_playing_scale,
        };
        // Keys first, so that what they change is drawn in this same frame.
        self.input(ui, &env, two_pages);
        let focus = if two_pages { self.focus } else { Focus::Albums };
        // Panels first, so the page gets what is left. The playbar's top edge is its progress line.
        if let (Some(song), Some(status)) = (current, &status) {
            let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::ZERO);
            egui::Panel::bottom("playbar").frame(frame).show_separator_line(false).show(ui, |ui| {
                if playbar::show(ui, &mut self.playbar, status, song, &self.backend) {
                    self.focus = self.focus.toggled();
                }
            });
        }
        // Remember the view for the next start.
        if self.state.view != Some(self.view) {
            self.state.view = Some(self.view);
            state::save(&self.state);
        }

        let chosen = self.pages(ui, &env, current, focus, error.as_deref());

        // Playing an album replaced the queue, which is therefore in number order again.
        if std::mem::take(&mut self.albums.played) {
            self.np.reset_sort();
        }
        // A click on an option; a page that was asked for options says which item they are for.
        if let Some(action) = chosen {
            self.run_option(action, &albums);
        }
        if let Some(target) = self.albums.prompt.take_target().or_else(|| self.np.prompt.take_target()) {
            self.options = Some(Options::new(target));
            ui.ctx().request_repaint();
        }
    }
}

impl App {
    /// Ctrl +/- changes egui's zoom factor; remember it for the next start unless the config sets one.
    fn remember_zoom(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        if (zoom - self.zoom).abs() > 1e-3 {
            self.zoom = zoom;
            if self.remember_zoom {
                self.state.ui_scale = Some(zoom);
                state::save(&self.state);
            }
        }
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
    fn input(&mut self, ui: &egui::Ui, env: &Env, two_pages: bool) {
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

    /// The page or pages: both side by side, or the one with the focus; the options and the keybinds take Now playing's
    /// place, or the whole window in the single view. Returns what a click on an option chose.
    fn pages(
        &mut self,
        ui: &mut egui::Ui,
        env: &Env,
        current: Option<&Track>,
        focus: Focus,
        error: Option<&str>,
    ) -> Option<options::Action> {
        let space = ui.available_size();
        self.wide = space.x > space.y;
        // What can be drawn, each as a closure over what it needs, so the layouts below only say what goes where.
        let backend = &self.backend;
        let (help, keys) = (self.help, &self.keys);
        // What takes Now playing's place while open.
        let pane_open = help || self.options.is_some();
        let pane = |ui: &mut egui::Ui, o: &mut Option<Options>, covers: &mut Covers| match o {
            _ if help => {
                help::show(ui, keys, env.np_scale);
                None
            }
            Some(o) => options::show(ui, o, env, covers),
            None => None,
        };
        let now_playing = |ui: &mut egui::Ui, st: &mut now_playing::State, covers: &mut Covers, song: &Track| {
            now_playing::show(ui, st, st.prompt.item && focus == Focus::NowPlaying, env, song, covers, backend)
        };
        let grid = |ui: &mut egui::Ui, st: &mut albums::State, covers: &mut Covers| {
            if let Some(e) = error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            albums::show(ui, st, st.prompt.item && focus == Focus::Albums, env, covers, backend)
        };
        let mut chosen = None;
        let playbar = current.is_some();
        let (page, grid_page) = (layout::page(ui.style(), playbar), layout::grid(ui.style(), playbar));
        match (self.view, current) {
            // Both pages: Now playing (or the pane in its place) in a panel, the albums in the rest.
            (View::Split, Some(song)) => {
                let (panel, frame) = layout::now_playing(ui.style(), ui.available_size(), self.sides, help);
                let pane_side = panel.frame(frame).show(ui, |ui| {
                    if pane_open {
                        chosen = pane(ui, &mut self.options, &mut self.covers);
                    } else {
                        now_playing(ui, &mut self.np, &mut self.covers, song);
                    }
                });
                let rest = egui::CentralPanel::default()
                    .frame(grid_page)
                    .show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers));
                let pages = [(pane_side.response.rect, Focus::NowPlaying), (rest.response.rect, Focus::Albums)];
                self.focus_under_pointer(ui, env.pointed, pages);
            }
            // Otherwise one thing fills the window: the pane,
            _ if pane_open => {
                egui::CentralPanel::default()
                    .frame(page)
                    .show(ui, |ui| chosen = pane(ui, &mut self.options, &mut self.covers));
            }
            // Now playing,
            (View::Single, Some(song)) if focus == Focus::NowPlaying => {
                egui::CentralPanel::default()
                    .frame(page)
                    .show(ui, |ui| now_playing(ui, &mut self.np, &mut self.covers, song));
            }
            // or the albums.
            _ => {
                egui::CentralPanel::default()
                    .frame(grid_page)
                    .show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers));
            }
        }
        chosen
    }

    /// The pointer picks the focused page in the split view, only when it moves (or the focus keys would be undone).
    fn focus_under_pointer(&mut self, ui: &egui::Ui, pointed: bool, pages: [(egui::Rect, Focus); 2]) {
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
    let fixed = [
        (Key::ArrowUp, Nav::Up),
        (Key::ArrowDown, Nav::Down),
        (Key::ArrowLeft, Nav::Left),
        (Key::ArrowRight, Nav::Right),
        (Key::Enter, Nav::Enter),
    ]
    .into_iter()
    .find(|(key, _)| keyboard::plain(event, *key) && (typing || !matches!(key, Key::ArrowLeft | Key::ArrowRight)))
    .map(|(_, nav)| nav);
    fixed.or_else(|| {
        [(&k.up, Nav::Up), (&k.down, Nav::Down), (&k.left, Nav::Left), (&k.right, Nav::Right)]
            .into_iter()
            .find(|(key, _)| !prompting && key.pressed(event))
            .map(|(_, nav)| nav)
    })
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
