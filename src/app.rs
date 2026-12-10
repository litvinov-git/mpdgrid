use crate::{
    backend::{Backend, Cmd}, config::{Config, Keys}, covers::Covers,
    pages::{albums, now_playing, prompt::Prompt}, playbar, state::{self, State}, view::{Focus, Nav, View},
};
use egui::{Event, Key};
use mpd::Song;
use fastframe_ui::{Command, CommandDialog, CommandItem};

pub struct App {
    backend: Backend,
    covers: Covers,
    /// Split (both pages) or single (the focused page alone); remembered between runs.
    view: View,
    /// The page the keys act on; Tab switches it, and in the single view it is the page shown.
    focus: Focus,
    /// Whether the focus is shown and takes the keys. Escape turns it off; a move key, Tab or the pointer entering
    /// the other pane turns it back on.
    active: bool,
    /// The focus on the previous frame, to notice when Now playing gets it.
    last_focus: Focus,
    /// Tab presses seen since the last frame.
    tab: i32,
    albums: albums::State,
    np: now_playing::State,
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
            focus: Focus::Albums, active: true, last_focus: Focus::Albums, tab: 0, albums: Default::default(), np: Default::default(),
            keys: cfg.keys.clone(), help: false, playbar: Default::default(), now_playing_scale: cfg.now_playing_scale,
            state, remember_zoom: cfg.ui_scale.is_none(), zoom, scrolling: Default::default(),
        }
    }

    /// The prompt of the page that has the keyboard.
    fn prompt(&mut self, two_pages: bool) -> &mut Prompt {
        if !two_pages || self.focus == Focus::Albums { &mut self.albums.prompt } else { &mut self.np.prompt }
    }

    /// Hands an event to the page with the focus: its search, sort and options keys.
    fn to_page(&mut self, event: &Event, c: &Ctx) {
        if !c.two_pages || self.focus == Focus::Albums {
            self.albums.handle(event, &self.keys, c.playlists);
        } else {
            self.np.handle(event, &self.keys, c.playlists, c.queue, c.playing, &self.backend);
        }
    }

    /// One key event. An open keybinds list takes the keyboard, then open options; the search field takes the
    /// letters; otherwise the keys move, switch the view, play and pause, or go to the page's search and sort.
    fn on_event(&mut self, event: &Event, c: &Ctx) {
        let k = &self.keys;
        let text = if let Event::Text(t) = event { Some(t.as_str()) } else { None };
        let pressed = |key: Key| matches!(event, Event::Key { key: pressed, pressed: true, .. } if *pressed == key);
        if self.help {
            if text == Some(k.help.as_str()) {
                self.help = false;
            }
            return;
        }
        let (prompting, modal, takes_text) = {
            let p = self.prompt(c.two_pages);
            (p.prompting(), p.modal(), p.takes_text())
        };
        let k = &self.keys;
        if modal {
            self.to_page(event, c);
            return;
        }
        let arrow = [(Key::ArrowUp, Nav::Up), (Key::ArrowDown, Nav::Down), (Key::ArrowLeft, Nav::Left), (Key::ArrowRight, Nav::Right), (Key::Enter, Nav::Enter)]
            .into_iter().find(|(key, _)| pressed(*key)).map(|(_, nav)| nav);
        let letter = text.filter(|_| !prompting).and_then(|t| {
            [(&k.up, Nav::Up), (&k.down, Nav::Down), (&k.left, Nav::Left), (&k.right, Nav::Right)].into_iter().find(|(key, _)| key.as_str() == t).map(|(_, nav)| nav)
        });
        if let Some(nav) = arrow.or(letter) {
            // A move key brings the focus back first; Enter then only does that.
            if !self.active {
                self.active = true;
                if nav == Nav::Enter {
                    return;
                }
            }
            // The sort list takes letters only.
            if !(prompting && !takes_text) {
                if !c.two_pages || self.focus == Focus::Albums { self.albums.nav(nav) } else { self.np.nav(nav) }
            }
        } else if !prompting && text == Some(k.view.as_str()) {
            self.view = self.view.toggled();
        } else if !prompting && text == Some(k.help.as_str()) {
            self.help = true;
        } else if pressed(Key::Space) && !takes_text {
            self.backend.send(Cmd::Toggle);
        } else if pressed(Key::Escape) && !prompting {
            self.active = false;
        } else {
            self.to_page(event, c);
            // Opening the search, the sort list or the options is a use of the focus.
            if self.prompt(c.two_pages).prompting() {
                self.active = true;
            }
        }
    }
}

/// What the key handling needs to know about the app this frame.
struct Ctx<'a> {
    queue: &'a [Song],
    playing: Option<usize>,
    playlists: &'a [String],
    two_pages: bool,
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

        let (albums, queue, status, error, playlists) = {
            let s = self.backend.shared.lock().unwrap();
            (s.albums.clone(), s.queue.clone(), s.status.clone(), s.error.clone(), s.playlists.clone())
        };
        let current = status.as_ref().and_then(|s| s.song).and_then(|p| queue.get(p.pos as usize));
        let playing = status.as_ref().and_then(|s| s.song).map(|p| p.pos as usize);

        // Without a song there is only the album grid. Tab switches the focus between the two pages.
        let two_pages = current.is_some();
        if !two_pages {
            self.focus = Focus::Albums;
        } else if self.tab % 2 == 1 {
            // With the focus off, Tab brings it back where it was.
            if self.active {
                self.focus = self.focus.toggled();
            }
            self.active = true;
        }
        self.tab = 0;

        // The arrow keys, the options key and, while options are open, the typed keys are ours: no widget under them
        // (the search field, say) should see them. The keybinds list, when open, uses the keys itself.
        let ctx = Ctx { queue: &queue, playing, playlists: &playlists, two_pages };
        let events = ui.input(|i| i.events.clone());
        for event in &events {
            self.on_event(event, &ctx);
        }
        if !self.help {
            let (options, swallow) = (self.keys.options.clone(), self.prompt(two_pages).swallows_keys());
            let ours = |e: &Event| match e {
                Event::Key { key: Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight, .. } => true,
                Event::Text(t) => *t == options || swallow,
                Event::Key { key, .. } => swallow && *key != Key::Escape,
                _ => false,
            };
            ui.input_mut(|i| i.events.retain(|e| !ours(e)));
        }
        let focus = if two_pages { self.focus } else { Focus::Albums };
        // Now playing's cursor starts on the playing song when it gets the focus.
        if focus == Focus::NowPlaying && self.last_focus != Focus::NowPlaying {
            self.np.focus_playing(playing.unwrap_or(0));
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
        let active = self.active;
        let now_playing = |ui: &mut egui::Ui, st: &mut now_playing::State, covers: &mut Covers, song: &mpd::Song| {
            now_playing::show(ui, st, active && focus == Focus::NowPlaying, &playlists, &albums, &queue, song, scale, covers, backend)
        };
        let grid = |ui: &mut egui::Ui, st: &mut albums::State, covers: &mut Covers| {
            if let Some(e) = &error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            albums::show(ui, st, active && focus == Focus::Albums, &playlists, &albums, covers, backend)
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
                let np_rect = panel.resizable(false).show_separator_line(false).frame(frame).show(ui, |ui| now_playing(ui, &mut self.np, &mut self.covers, song)).response.rect;
                let grid_rect = egui::CentralPanel::default().frame(page(ui.style())).show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers)).response.rect;
                // The focus follows the pointer into the other pane, unless a prompt is open in this one.
                let pointer = ui.input(|i| (i.pointer.delta() != egui::Vec2::ZERO).then(|| i.pointer.hover_pos()).flatten());
                let over = pointer.and_then(|p| if np_rect.contains(p) { Some(Focus::NowPlaying) } else if grid_rect.contains(p) { Some(Focus::Albums) } else { None });
                if let Some(pane) = over.filter(|pane| *pane != self.focus) {
                    if !self.prompt(true).prompting() {
                        // The pane takes the focus, but its cursor stays where it was: it is not sent back to the
                        // playing song as when Tab brings the focus.
                        self.focus = pane;
                        self.last_focus = pane;
                        self.active = true;
                    }
                }
            }
            (View::Single, Some(song)) if focus == Focus::NowPlaying => {
                egui::CentralPanel::default().frame(page(ui.style())).show(ui, |ui| now_playing(ui, &mut self.np, &mut self.covers, song));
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
            typed("Search the albums or the songs", &k.search),
            typed("Sort the albums or the songs", &k.sort),
            typed("Options for the selected album or song", &k.options),
            typed("Switch the view (split / single)", &k.view),
            typed("Show this list", &k.help),
            typed("Up", &k.up),
            typed("Down", &k.down),
            typed("Left", &k.left),
            typed("Right", &k.right),
            fixed("Play the selected", Modifiers::NONE, Key::Enter),
            fixed("Play / pause", Modifiers::NONE, Key::Space),
            fixed("Switch the focus (now playing / albums)", Modifiers::NONE, Key::Tab),
            fixed("Close, then unfocus", Modifiers::NONE, Key::Escape),
            fixed("Zoom in", Modifiers::CTRL, Key::Plus),
            fixed("Zoom out", Modifiers::CTRL, Key::Minus),
        ]);
        let mut open = self.help;
        CommandDialog::new(&mut open).show(ctx, palette);
        self.help = open;
    }
}
