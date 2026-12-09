use crate::{
    backend::{Backend, Cmd}, config::{Config, Keys}, covers::Covers,
    pages::{albums, now_playing}, playbar, state::{self, State}, view::{Focus, Nav, View},
};
use egui::{Event, Key};
use fastframe_ui::{Command, CommandDialog, CommandItem};

pub struct App {
    backend: Backend,
    covers: Covers,
    /// Split (both pages) or single (the focused page alone); remembered between runs.
    view: View,
    /// The page the keys act on; Tab switches it, and in the single view it is the page shown.
    focus: Focus,
    /// The focus on the previous frame, to notice when Now playing gets it.
    last_focus: Focus,
    /// Tab presses seen since the last frame.
    tab: i32,
    albums: albums::State,
    /// Now playing's cursor: the queue row Enter plays; `cursor_moved` scrolls it into view.
    cursor: usize,
    cursor_moved: bool,
    keys: Keys,
    /// The keybinds list is open.
    help: bool,
    playbar: playbar::State,
    now_playing_scale: f32,
    /// What is saved between runs: the view, and the last scale when the config sets none.
    state: State,
    remember_zoom: bool,
    zoom: f32,
    /// Wheel and touchpad scrolling that feels like the platform's.
    scrolling: fastframe_scroll::Scrolling,
}

impl App {
    pub fn new(backend: Backend, cfg: &Config, state: State, zoom: f32) -> Self {
        Self {
            backend, covers: Covers::new(cfg.mpd_addr.clone()), view: state.view.unwrap_or(View::Split),
            focus: Focus::Albums, last_focus: Focus::Albums, tab: 0, albums: Default::default(), cursor: 0, cursor_moved: false,
            keys: cfg.keys.clone(), help: false, playbar: Default::default(), now_playing_scale: cfg.now_playing_scale,
            state, remember_zoom: cfg.ui_scale.is_none(), zoom, scrolling: Default::default(),
        }
    }

    /// One key event. An open keybinds list takes the keyboard; the search field takes the letters; otherwise the
    /// keys move, switch the view, play and pause, or go to the albums' search and sort.
    fn on_event(&mut self, event: &Event, queue_len: usize, two_pages: bool) {
        let k = &self.keys;
        let text = if let Event::Text(t) = event { Some(t.as_str()) } else { None };
        let pressed = |key: Key| matches!(event, Event::Key { key: pressed, pressed: true, .. } if *pressed == key);
        if self.help {
            if text == Some(k.help.as_str()) {
                self.help = false;
            }
            return;
        }
        let (searching, prompting) = (self.albums.searching(), self.albums.prompting());
        let arrow = [(Key::ArrowUp, Nav::Up), (Key::ArrowDown, Nav::Down), (Key::ArrowLeft, Nav::Left), (Key::ArrowRight, Nav::Right), (Key::Enter, Nav::Enter)]
            .into_iter().find(|(key, _)| pressed(*key)).map(|(_, nav)| nav);
        let letter = text.filter(|_| !prompting).and_then(|t| {
            [(&k.up, Nav::Up), (&k.down, Nav::Down), (&k.left, Nav::Left), (&k.right, Nav::Right)].into_iter().find(|(key, _)| key.as_str() == t).map(|(_, nav)| nav)
        });
        if let Some(nav) = arrow.or(letter) {
            self.navigate(nav, queue_len, two_pages);
        } else if !prompting && text == Some(k.view.as_str()) {
            self.view = self.view.toggled();
        } else if !prompting && text == Some(k.help.as_str()) {
            self.help = true;
        } else if pressed(Key::Space) && !searching {
            self.backend.send(Cmd::Toggle);
        } else if pressed(Key::Escape) && !prompting && two_pages && self.focus == Focus::NowPlaying {
            self.focus = Focus::Albums;
        } else {
            self.albums.handle(event, k);
            // Searching and sorting happen on the albums.
            if self.albums.prompting() {
                self.focus = Focus::Albums;
            }
        }
    }

    /// An arrow, a move letter or Enter: acts on the page that has the focus.
    fn navigate(&mut self, nav: Nav, queue_len: usize, two_pages: bool) {
        if self.albums.prompting() && !self.albums.searching() {
            return; // the sort list takes letters only
        }
        if !two_pages || self.focus == Focus::Albums {
            self.albums.nav(nav);
            return;
        }
        match nav {
            Nav::Up | Nav::Left => self.cursor = self.cursor.saturating_sub(1),
            Nav::Down | Nav::Right => self.cursor = (self.cursor + 1).min(queue_len.saturating_sub(1)),
            Nav::Enter => self.backend.send(Cmd::PlayPos(self.cursor as u32)),
        }
        self.cursor_moved = !matches!(nav, Nav::Enter);
    }
}

impl eframe::App for App {
    /// Takes Tab before egui uses it to move the keyboard focus around.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.retain(|e| match e {
            Event::Key { key: Key::Tab, pressed, modifiers, .. } => {
                if *pressed && !modifiers.ctrl && !modifiers.alt && !modifiers.command {
                    self.tab += 1;
                }
                false
            }
            _ => true,
        });
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // First thing in the frame, before any scroll area reads the input.
        self.scrolling.apply(ui.ctx());
        // Ctrl +/- changes egui's zoom factor; remember it for the next start unless the config sets one.
        let zoom = ui.ctx().zoom_factor();
        if (zoom - self.zoom).abs() > 1e-3 {
            self.zoom = zoom;
            if self.remember_zoom {
                self.state.ui_scale = Some(zoom);
                state::save(&self.state);
            }
        }

        let (albums, queue, status, error) = {
            let s = self.backend.shared.lock().unwrap();
            (s.albums.clone(), s.queue.clone(), s.status.clone(), s.error.clone())
        };
        let current = status.as_ref().and_then(|s| s.song).and_then(|p| queue.get(p.pos as usize));
        let playing = status.as_ref().and_then(|s| s.song).map(|p| p.pos as usize);

        // Without a song there is only the album grid. Tab switches the focus between the two pages.
        let two_pages = current.is_some();
        if !two_pages {
            self.focus = Focus::Albums;
        } else if self.tab % 2 == 1 {
            self.focus = self.focus.toggled();
        }
        self.tab = 0;

        // The arrow keys and Enter are ours (the keybinds list, when open, uses them itself).
        if !self.help {
            let ours = |e: &Event| matches!(e, Event::Key { key: Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight, .. });
            let events = ui.input(|i| i.events.clone());
            ui.input_mut(|i| i.events.retain(|e| !ours(e)));
            for event in &events {
                self.on_event(event, queue.len(), two_pages);
            }
        } else {
            for event in ui.input(|i| i.events.clone()) {
                self.on_event(&event, queue.len(), two_pages);
            }
        }
        let focus = if two_pages { self.focus } else { Focus::Albums };
        // Now playing's cursor starts on the playing song when it gets the focus.
        if focus == Focus::NowPlaying && self.last_focus != Focus::NowPlaying {
            self.cursor = playing.unwrap_or(0);
            self.cursor_moved = true;
        }
        self.last_focus = focus;

        // Panels first, so the page gets what is left. The playbar's top edge is its progress line.
        if let (Some(song), Some(status)) = (current, &status) {
            let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::ZERO);
            egui::Panel::bottom("playbar").frame(frame).show_separator_line(false).show(ui, |ui| {
                if playbar::show(ui, &mut self.playbar, status, song, &self.backend) {
                    self.focus = self.focus.toggled();
                }
            });
        }

        if self.state.view != Some(self.view) {
            self.state.view = Some(self.view);
            state::save(&self.state);
        }

        let (backend, scale) = (&self.backend, self.now_playing_scale);
        let cursor = (focus == Focus::NowPlaying).then_some(self.cursor.min(queue.len().saturating_sub(1)));
        let scroll = std::mem::take(&mut self.cursor_moved);
        let now_playing = |ui: &mut egui::Ui, covers: &mut Covers, song: &mpd::Song| {
            now_playing::show(ui, &albums, &queue, song, scale, cursor, scroll, covers, backend)
        };
        let grid = |ui: &mut egui::Ui, st: &mut albums::State, covers: &mut Covers| {
            if let Some(e) = &error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            albums::show(ui, st, focus == Focus::Albums, &albums, covers, backend)
        };

        // With the playbar below, the pages run right down to its progress line.
        let page = |style: &egui::Style| egui::Frame::central_panel(style).inner_margin(egui::Margin { bottom: if current.is_some() { 0 } else { 8 }, ..egui::Margin::same(8) });
        match (self.view, current) {
            (View::Split, Some(song)) => {
                let avail = ui.available_size();
                let panel = if avail.x > avail.y {
                    egui::Panel::left("now_playing").exact_size(avail.x / 2.0)
                } else {
                    egui::Panel::top("now_playing").exact_size(avail.y / 2.0)
                };
                // Same frame (margins) as the grid's central panel, so the cover lines up with the first row of covers.
                let frame = page(ui.style());
                panel.resizable(false).show_separator_line(false).frame(frame).show(ui, |ui| now_playing(ui, &mut self.covers, song));
                egui::CentralPanel::default().frame(page(ui.style())).show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers));
            }
            (View::Single, Some(song)) if focus == Focus::NowPlaying => {
                egui::CentralPanel::default().frame(page(ui.style())).show(ui, |ui| now_playing(ui, &mut self.covers, song));
            }
            _ => {
                egui::CentralPanel::default().frame(page(ui.style())).show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers));
            }
        }

        self.keybinds(ui.ctx());
    }
}

impl App {
    /// The keybinds, as a FastFrame command palette without a search field; Escape or a click outside closes it.
    fn keybinds(&mut self, ctx: &egui::Context) {
        use egui::{KeyboardShortcut, Modifiers};
        let k = &self.keys;
        let typed = |label: &str, key: &str| match crate::pages::shortcut(key, false) {
            Some(s) => CommandItem::new(label).shortcut(s),
            None => CommandItem::new(format!("{label} ({key})")),
        };
        let fixed = |label: &str, mods: Modifiers, key: Key| CommandItem::new(label).shortcut(KeyboardShortcut::new(mods, key));
        let palette = Command::new("keybinds").searchable(false).max_height(460.0).items([
            typed("Search albums", &k.search),
            typed("Sort albums", &k.sort),
            typed("Switch the view (split / single)", &k.view),
            typed("Show this list", &k.help),
            typed("Up", &k.up),
            typed("Down", &k.down),
            typed("Left", &k.left),
            typed("Right", &k.right),
            fixed("Play the selected", Modifiers::NONE, Key::Enter),
            fixed("Play / pause", Modifiers::NONE, Key::Space),
            fixed("Switch the focus (now playing / albums)", Modifiers::NONE, Key::Tab),
            fixed("Back to the albums", Modifiers::NONE, Key::Escape),
            fixed("Zoom in", Modifiers::CTRL, Key::Plus),
            fixed("Zoom out", Modifiers::CTRL, Key::Minus),
        ]);
        let mut open = self.help;
        CommandDialog::new(&mut open).show(ctx, palette);
        self.help = open;
    }
}
