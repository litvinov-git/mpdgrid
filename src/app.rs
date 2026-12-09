use crate::{
    backend::Backend, config::Config, covers::Covers,
    layout::{self, Layout}, pages::{albums, now_playing}, playbar, state::{self, State},
};

pub struct App {
    backend: Backend,
    covers: Covers,
    layout: Layout,
    layouts: Vec<Layout>,
    /// Tab presses seen since the last frame: +1 per Tab, -1 per Shift+Tab.
    tab: i32,
    albums: albums::State,
    playbar: playbar::State,
    now_playing_scale: f32,
    /// What is saved between runs: the last layout, and the last scale when the config sets none.
    state: State,
    remember_zoom: bool,
    zoom: f32,
    /// Wheel and touchpad scrolling that feels like the platform's.
    scrolling: fastframe_scroll::Scrolling,
}

impl App {
    pub fn new(backend: Backend, cfg: &Config, state: State, zoom: f32) -> Self {
        // Start in the layout used last time, if it is still enabled.
        let layout = state.layout.filter(|l| cfg.layouts.contains(l)).unwrap_or(cfg.layouts[0]);
        Self {
            backend, covers: Covers::new(cfg.mpd_addr.clone()), layout, layouts: cfg.layouts.clone(), tab: 0,
            albums: Default::default(), playbar: Default::default(), now_playing_scale: cfg.now_playing_scale,
            state, remember_zoom: cfg.ui_scale.is_none(), zoom, scrolling: Default::default(),
        }
    }

    /// Where a click on the playbar goes: from the grid to Now playing (or Split), from anywhere else back.
    fn toggled(&self) -> Layout {
        let enabled = |l| self.layouts.contains(&l);
        if self.layout == Layout::Albums {
            [Layout::NowPlaying, Layout::Split].into_iter().find(|l| enabled(*l)).unwrap_or(self.layout)
        } else if enabled(Layout::Albums) {
            Layout::Albums
        } else {
            self.layout
        }
    }
}

impl eframe::App for App {
    /// Takes Tab before egui uses it to move the keyboard focus around.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.retain(|e| match e {
            egui::Event::Key { key: egui::Key::Tab, pressed, modifiers, .. } => {
                if *pressed && !modifiers.ctrl && !modifiers.alt && !modifiers.command {
                    self.tab += if modifiers.shift { -1 } else { 1 };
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

        // Tab cycles the enabled layouts. Anything but the grid needs a song, so with none the grid is shown
        // without forgetting the chosen layout.
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if current.is_some() {
            if self.tab != 0 {
                self.layout = layout::step(&self.layouts, self.layout, self.tab);
            }
            if esc && self.layout == Layout::NowPlaying && self.layouts.contains(&Layout::Albums) {
                self.layout = Layout::Albums;
            }
        }
        self.tab = 0;
        let shown = if current.is_some() { self.layout } else { Layout::Albums };

        // Panels first, so the page gets what is left.
        if let (Some(song), Some(status)) = (current, &status) {
            egui::Panel::bottom("playbar").show(ui, |ui| {
                if playbar::show(ui, &mut self.playbar, status, song, &self.backend) {
                    self.layout = self.toggled();
                }
            });
        }

        if self.state.layout != Some(self.layout) {
            self.state.layout = Some(self.layout);
            state::save(&self.state);
        }

        let (backend, scale) = (&self.backend, self.now_playing_scale);
        let now_playing = |ui: &mut egui::Ui, covers: &mut Covers, song: &mpd::Song| {
            now_playing::show(ui, &albums, &queue, song, scale, covers, backend)
        };
        let grid = |ui: &mut egui::Ui, st: &mut albums::State, covers: &mut Covers| {
            if let Some(e) = &error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            albums::show(ui, st, &albums, covers, backend)
        };

        match (shown, current) {
            (Layout::NowPlaying, Some(song)) => {
                egui::CentralPanel::default().show(ui, |ui| now_playing(ui, &mut self.covers, song));
            }
            (Layout::Split, Some(song)) => {
                let avail = ui.available_size();
                let panel = if avail.x > avail.y {
                    egui::Panel::left("now_playing").exact_size(avail.x / 2.0)
                } else {
                    egui::Panel::top("now_playing").exact_size(avail.y / 2.0)
                };
                // Same frame (margins) as the grid's central panel, so the cover lines up with the top buttons.
                let frame = egui::Frame::central_panel(ui.style());
                panel.resizable(false).frame(frame).show(ui, |ui| now_playing(ui, &mut self.covers, song));
                egui::CentralPanel::default().show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers));
            }
            _ => {
                egui::CentralPanel::default().show(ui, |ui| grid(ui, &mut self.albums, &mut self.covers));
            }
        }
    }
}
