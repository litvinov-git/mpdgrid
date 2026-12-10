//! The state behind the window: the focus, the view, both pages, the options and the keys. It is the UI thread's
//! `App`; the window only shows what is set here and reports keys and clicks back.

use crate::{
    backend::{self, Cmd},
    config::{Config, Keys},
    covers::{self, Covers},
    details,
    library::{self, Album, Sort},
    state::{self, State, View},
    ui::{Cell, CellRow, Choice, Detail, MainWindow, SongRow},
};
use mpd::{Song, Status};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, mpsc::Sender};

/// Smallest and largest UI scale, and the step of Ctrl +/-.
const ZOOM: (f32, f32, f32) = (0.5, 4.0, 0.1);

/// What a page has open above its list.
#[derive(Clone, Copy, Default, PartialEq)]
enum Mode {
    #[default]
    Idle,
    Search,
    Sort,
}

impl Mode {
    fn name(self) -> SharedString {
        match self {
            Mode::Idle => "",
            Mode::Search => "search",
            Mode::Sort => "sort",
        }
        .into()
    }
}

/// One of the two pages: its prompt, the items shown and the highlight.
#[derive(Default)]
struct Page {
    mode: Mode,
    /// Indices into the library (albums) or the queue (songs), in the order shown.
    shown: Vec<usize>,
    selected: usize,
}

/// Which step of the options is showing.
#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Menu,
    Playlists,
    Name,
}

/// The pages' indices in `App::pages`.
const ALBUMS: usize = 0;
const QUEUE: usize = 1;

/// Everything the UI thread keeps.
pub struct App {
    window: slint::Weak<MainWindow>,
    tx: Sender<Cmd>,
    keys: Keys,
    library: Arc<Vec<Album>>,
    queue: Vec<Song>,
    playlists: Vec<String>,
    playing: Option<usize>,
    pages: [Page; 2],
    view: View,
    /// The page the keys act on; without a song only the albums exist.
    focus: usize,
    /// Whether the focus is shown. Escape turns it off; a move key, Tab or the pointer turns it back on.
    active: bool,
    /// The album folder or song file the options pane is for.
    options: Option<String>,
    stage: Stage,
    help: bool,
    sort: Sort,
    flipped: bool,
    seed: u64,
    columns: usize,
    /// What is saved between runs: the view, and the last scale when the config sets none.
    saved: State,
    remember_zoom: bool,
    zoom: f32,
    /// The window system's own scale factor, which the zoom multiplies, and the product last applied.
    base_scale: f32,
    applied_scale: f32,
}

thread_local! {
    /// The app lives on the UI thread; workers reach it through `with`.
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app. Must be called on the UI thread.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|app| app.borrow_mut().as_mut().map(f))
}

impl App {
    /// Builds the app for `window`, wires the window's callbacks to it and starts the worker threads.
    pub fn start(window: &MainWindow, cfg: Config) {
        let weak = window.as_weak();
        covers::install(Covers::new(cfg.mpd_addr.clone(), weak.clone()));
        let tx = backend::spawn(cfg.clone(), weak);
        let saved = state::load();
        let app = App {
            window: window.as_weak(),
            tx,
            keys: cfg.keys.clone(),
            library: Default::default(),
            queue: vec![],
            playlists: vec![],
            playing: None,
            pages: Default::default(),
            view: saved.view.unwrap_or(View::Split),
            focus: ALBUMS,
            active: true,
            options: None,
            stage: Stage::Menu,
            help: false,
            sort: Sort::Artist,
            flipped: false,
            seed: 0,
            columns: 1,
            // A configured scale wins; otherwise the last one used (and keep remembering it).
            zoom: cfg.ui_scale.or(saved.ui_scale).unwrap_or(1.0).clamp(ZOOM.0, ZOOM.1),
            remember_zoom: cfg.ui_scale.is_none(),
            saved,
            base_scale: 1.0,
            applied_scale: 1.0,
        };
        window.set_np_scale(cfg.now_playing_scale);
        window.set_keybinds(model(app.keybinds()));
        app.show_layout(window);
        APP.with(|a| *a.borrow_mut() = Some(app));
        wire(window);
        slint::Timer::single_shot(Default::default(), || {
            with(App::rescaled);
        });
    }

    fn window(&self) -> MainWindow {
        self.window.unwrap()
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    // What the worker publishes.

    pub fn set_library(&mut self, albums: Vec<Album>) {
        self.library = Arc::new(albums);
        covers::with(|c| c.set_library(self.library.clone()));
        self.window().set_error("".into());
        self.refresh_albums();
        self.show_song();
    }

    pub fn set_queue(&mut self, queue: Vec<Song>) {
        self.queue = queue;
        self.refresh_queue(false);
        self.show_song();
    }

    pub fn set_playlists(&mut self, names: Vec<String>) {
        let tiles = names.iter().take(9).enumerate();
        let tiles = tiles.map(|(i, n)| Choice { key: (i + 1).to_string().into(), name: n.into(), bold: false });
        self.window().set_playlist_tiles(model(tiles.collect()));
        self.playlists = names;
    }

    pub fn set_error(&mut self, error: String) {
        self.window().set_error(error.into());
    }

    pub fn set_status(&mut self, status: &Status) {
        let window = self.window();
        let playing = status.song.map(|p| p.pos as usize);
        let elapsed = status.elapsed.map_or(0.0, |d| d.as_secs_f32());
        let duration = status.duration.map_or(0.0, |d| d.as_secs_f32());
        window.set_playing_now(status.state == mpd::State::Play);
        window.set_duration(duration);
        window.set_elapsed(elapsed);
        window.set_time(times(elapsed, duration));
        if playing != self.playing {
            self.playing = playing;
            self.show_song();
        }
    }

    /// Everything that depends on which song is playing, if any.
    fn show_song(&mut self) {
        let window = self.window();
        let song = self.playing.and_then(|p| self.queue.get(p));
        let had = window.get_has_song();
        window.set_has_song(song.is_some());
        window.set_playing(self.playing.map_or(-1, |p| p as i32));
        let tag = |s: &Song, name: &str| {
            s.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map_or(String::new(), |(_, v)| v.clone())
        };
        let (line, album, artist, file) = match song {
            Some(s) => {
                let title = details::title(s);
                let line = s.artist.as_ref().map_or(title.clone(), |a| format!("{title} — {a}"));
                (line, tag(s, "Album"), s.artist.clone().unwrap_or_default(), s.file.clone())
            }
            None => Default::default(),
        };
        window.set_song_line(line.into());
        window.set_album(album.into());
        window.set_artist(artist.into());
        window.set_current_file(file.into());
        if had != song.is_some() {
            self.show_layout(&window);
        }
    }

    // Lists.

    /// Sorts or searches the albums and lays them out in rows.
    fn refresh_albums(&mut self) {
        let query = self.window().get_album_query();
        let all: Vec<&Album> = if query.trim().is_empty() {
            let mut all: Vec<&Album> = self.library.iter().collect();
            self.sort.apply(&mut all, self.flipped, self.seed);
            all
        } else {
            library::search(&self.library, &query)
        };
        // Both are references into the library, so the address says which album it is.
        self.pages[ALBUMS].shown =
            all.iter().filter_map(|a| self.library.iter().position(|b| std::ptr::eq(*a, b))).collect();
        self.lay_out_grid();
        self.show_selection(true);
    }

    fn lay_out_grid(&self) {
        let cell = |&i: &usize| {
            let a = &self.library[i];
            let subtitle = if a.year.is_empty() { a.artist.clone() } else { format!("{} · {}", a.artist, a.year) };
            Cell { path: a.dir.as_str().into(), title: a.name.as_str().into(), subtitle: subtitle.into() }
        };
        let shown = &self.pages[ALBUMS].shown;
        let rows = shown.chunks(self.columns).map(|row| CellRow { cells: model(row.iter().map(cell).collect()) });
        let window = self.window();
        window.set_grid_rows(model(rows.collect()));
        window.set_album_count(shown.len() as i32);
    }

    /// The queue's rows: all of it, or the matches of a search. `top` puts the highlight back at the start.
    fn refresh_queue(&mut self, top: bool) {
        let query = self.window().get_song_query();
        let haystack = |s: &Song| {
            let tag = |name: &str| s.tags.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v.as_str());
            let artist = s.artist.as_deref().unwrap_or("");
            format!("{} {artist} {}", s.title.as_deref().unwrap_or(&s.file), tag("Album")).to_lowercase()
        };
        self.pages[QUEUE].shown = if query.trim().is_empty() {
            (0..self.queue.len()).collect()
        } else {
            library::fuzzy(self.queue.iter().map(haystack), &query)
        };
        let row = |&i: &usize| {
            let s = &self.queue[i];
            let length = s.duration.map_or(String::new(), |d| details::fmt_time(d.as_secs_f64()));
            SongRow { pos: i as i32, title: details::title(s).into(), length: length.into() }
        };
        let rows: Vec<SongRow> = self.pages[QUEUE].shown.iter().map(row).collect();
        self.window().set_songs(model(rows));
        let page = &mut self.pages[QUEUE];
        page.selected = if top { 0 } else { page.selected.min(page.shown.len().saturating_sub(1)) };
        self.show_selection(false);
    }

    /// Tells the window where the highlights are and scrolls to the one of `page` that just changed.
    fn show_selection(&mut self, albums_top: bool) {
        if albums_top {
            self.pages[ALBUMS].selected = 0;
        }
        let window = self.window();
        window.set_album_selected(self.pages[ALBUMS].selected as i32);
        window.set_song_selected(self.pages[QUEUE].selected as i32);
        window.set_album_reveal_row((self.pages[ALBUMS].selected / self.columns) as i32);
        window.set_reveal_token(window.get_reveal_token() + 1);
    }

    // Layout and focus.

    /// The page the keys act on.
    fn page(&self) -> usize {
        if self.playing.and_then(|p| self.queue.get(p)).is_some() { self.focus } else { ALBUMS }
    }

    /// Sets everything about the layout, and moves the keyboard to where it now belongs.
    fn show_layout(&self, window: &MainWindow) {
        window.set_single(self.view == View::Single);
        window.set_page(self.page() as i32);
        window.set_active(self.active);
        window.set_album_mode(self.pages[ALBUMS].mode.name());
        window.set_song_mode(self.pages[QUEUE].mode.name());
        window.set_help(self.help);
        window.set_stage(
            match self.stage {
                Stage::Menu => "menu",
                Stage::Playlists => "playlists",
                Stage::Name => "name",
            }
            .into(),
        );
        let sorts = [(Sort::Artist, "A", "Artist"), (Sort::Title, "T", "Title"), (Sort::Year, "Y", "Year")]
            .into_iter()
            .chain([(Sort::Added, "N", "New"), (Sort::Random, "R", "Random")])
            .map(|(sort, key, name)| Choice { key: key.into(), name: name.into(), bold: sort == self.sort })
            .chain([Choice { key: "F".into(), name: "Flip".into(), bold: self.flipped }]);
        window.set_album_sorts(model(sorts.collect()));
        window.set_focus_token(window.get_focus_token() + 1);
    }

    fn changed(&mut self) {
        let window = self.window();
        self.show_layout(&window);
    }

    /// Gives `page` the keys. Now playing's highlight starts on the playing song.
    fn set_focus(&mut self, page: usize) {
        let was = self.page();
        self.focus = page;
        if self.page() == QUEUE && was != QUEUE && self.window().get_song_query().is_empty() {
            self.pages[QUEUE].selected = self.playing.unwrap_or(0);
            self.show_selection(false);
        }
        self.changed();
    }

    /// The pointer entered a page: it gets the keys.
    fn hovered(&mut self, page: usize) {
        // Called on every pointer move: only a change is worth acting on.
        let new = !self.active || self.focus != page;
        if new && self.options.is_none() && (self.window().get_has_song() || page == ALBUMS) {
            self.active = true;
            self.set_focus(page);
        }
    }

    fn set_columns(&mut self, columns: usize) {
        if columns.max(1) != self.columns {
            self.columns = columns.max(1);
            self.lay_out_grid();
            self.show_selection(false);
        }
    }

    fn save(&mut self) {
        self.saved.view = Some(self.view);
        if self.remember_zoom {
            self.saved.ui_scale = Some(self.zoom);
        }
        state::save(&self.saved);
    }

    /// Scales the whole UI by telling Slint the window's scale factor is the system's times the zoom.
    fn apply_zoom(&mut self) {
        let handle = self.window();
        let window = handle.window();
        let size = window.size();
        let scale_factor = self.base_scale * self.zoom;
        self.applied_scale = scale_factor;
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
        window.dispatch_event(WindowEvent::Resized { size: size.to_logical(scale_factor) });
    }

    /// The scale factor changed. If it was not by the zoom, the window system set its own: zoom on top of that.
    fn rescaled(&mut self) {
        let now = self.window().window().scale_factor();
        if (now - self.applied_scale).abs() > 0.001 {
            self.base_scale = now;
        }
        if (now - self.base_scale * self.zoom).abs() > 0.001 {
            self.apply_zoom();
        }
    }

    fn zoom_by(&mut self, steps: f32) {
        self.zoom = ((self.zoom / ZOOM.2 + steps).round() * ZOOM.2).clamp(ZOOM.0, ZOOM.1);
        self.apply_zoom();
        self.save();
    }

    // Actions.

    /// The files an album folder or a song file stands for.
    fn files(&self, path: &str) -> Vec<String> {
        self.library.iter().find(|a| a.dir == path).map_or_else(|| vec![path.to_string()], |a| a.files.clone())
    }

    /// The highlighted album folder or song file of the focused page.
    fn highlighted(&self) -> Option<String> {
        let page = &self.pages[self.page()];
        let &i = page.shown.get(page.selected)?;
        match self.page() {
            ALBUMS => self.library.get(i).map(|a| a.dir.clone()),
            _ => self.queue.get(i).map(|s| s.file.clone()),
        }
    }

    /// A move: left and right step by one, up and down by a row, never past the ends.
    fn step(&mut self, dx: isize, dy: isize) {
        let columns = if self.page() == ALBUMS { self.columns } else { 1 };
        let index = self.page();
        let page = &mut self.pages[index];
        let to = page.selected as isize + dx + dy * columns as isize;
        page.selected = to.clamp(0, page.shown.len().saturating_sub(1) as isize) as usize;
        self.show_selection(false);
    }

    /// Enter: play the highlighted item; a search closes.
    fn play_highlighted(&mut self) {
        let index = self.page();
        let page = &self.pages[index];
        let Some(&item) = page.shown.get(page.selected) else { return };
        match index {
            ALBUMS => self.send(Cmd::PlayAlbum(self.library[item].files.clone())),
            _ => self.send(Cmd::PlayPos(item as u32)),
        }
        if self.pages[index].mode == Mode::Search {
            self.set_mode(index, Mode::Idle);
        }
    }

    fn set_mode(&mut self, page: usize, mode: Mode) {
        let was = std::mem::replace(&mut self.pages[page].mode, mode);
        if was == Mode::Search && mode != Mode::Search {
            let window = self.window();
            if page == ALBUMS {
                window.set_album_query("".into());
                self.refresh_albums();
            } else {
                window.set_song_query("".into());
                self.refresh_queue(true);
            }
        }
        self.changed();
    }

    fn search_edited(&mut self, page: usize) {
        if page == ALBUMS {
            self.refresh_albums();
        } else {
            self.refresh_queue(true);
        }
    }

    /// A letter of a sort list.
    fn pick_sort(&mut self, page: usize, letter: &str) {
        if page == QUEUE {
            if self.reorder(letter) {
                self.set_mode(QUEUE, Mode::Idle);
            }
            return;
        }
        let Some(c) = letter.chars().next() else { return };
        if c == 'f' {
            self.flipped = !self.flipped;
        } else if let Some(sort) = Sort::from_key(c) {
            self.sort = sort;
            // A new shuffle each time.
            self.seed = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos() as u64);
        } else {
            return;
        }
        self.set_mode(ALBUMS, Mode::Idle);
        self.refresh_albums();
    }

    /// Reorders MPD's queue: "n" by disc and track number, "r" at random, "f" flipped. False for another letter.
    /// The song that is playing keeps playing.
    fn reorder(&mut self, letter: &str) -> bool {
        let number = |s: &Song, name: &str| {
            s.tags
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .and_then(|(_, v)| v.split('/').next()?.trim().parse::<u32>().ok())
                .unwrap_or(0)
        };
        let mut songs: Vec<&Song> = self.queue.iter().collect();
        match letter {
            "n" => songs.sort_by_key(|s| (number(s, "Disc"), number(s, "Track"), s.file.clone())),
            "r" => {
                let seed = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos() as u64);
                songs.sort_by_cached_key(|s| {
                    let mut h = DefaultHasher::new();
                    (seed, s.place.map(|p| p.id.0)).hash(&mut h);
                    h.finish()
                });
                // What plays now stays first; the others follow in the shuffled order.
                let now = self.playing.and_then(|p| self.queue.get(p));
                if let Some(i) = now.and_then(|now| songs.iter().position(|s| s.place == now.place)) {
                    let now = songs.remove(i);
                    songs.insert(0, now);
                }
            }
            "f" => songs.reverse(),
            _ => return false,
        }
        self.send(Cmd::Order(songs.iter().filter_map(|s| s.place.map(|p| p.id.0)).collect()));
        self.pages[QUEUE].selected = 0;
        true
    }

    // Options.

    /// The options of the highlighted item, or of the playing one when nothing is highlighted.
    fn open_options(&mut self) {
        let playing = self.playing.and_then(|p| self.queue.get(p)).map(|s| {
            let dir = Path::new(&s.file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            if self.page() == ALBUMS { dir } else { s.file.clone() }
        });
        let Some(path) = (if self.active { self.highlighted() } else { playing }) else { return };
        let item = details::item(&path, &self.library, &self.queue);
        let window = self.window();
        window.set_option_title(item.title.into());
        window.set_option_subtitle(item.subtitle.into());
        let rows = item.rows.into_iter().map(|(name, value)| Detail { name: name.into(), value: value.into() });
        window.set_details(model(rows.collect()));
        window.set_options(path.as_str().into());
        self.options = Some(path);
        self.set_stage(Stage::Menu);
    }

    fn close_options(&mut self) {
        self.options = None;
        self.window().set_options("".into());
        self.set_stage(Stage::Menu);
    }

    fn set_stage(&mut self, stage: Stage) {
        self.stage = stage;
        if stage != Stage::Name {
            self.window().set_playlist_name("".into());
        }
        self.changed();
    }

    /// An option, chosen by key or click.
    fn option(&mut self, action: &str, name: &str) {
        let Some(path) = self.options.clone() else { return };
        match action {
            "add-to" => return self.set_stage(Stage::Playlists),
            "new" => return self.set_stage(Stage::Name),
            "queue" => self.send(Cmd::Queue(self.files(&path))),
            "add" | "create" if !name.is_empty() => self.send(Cmd::Playlist(name.to_string(), self.files(&path))),
            _ => return,
        }
        self.close_options();
    }

    // Keys.

    /// A key while the options are open; false lets the playlist name field have it.
    fn options_key(&mut self, text: &str) -> bool {
        let letter = text.to_lowercase();
        let back = is(text, Key::Escape) || (self.stage != Stage::Name && letter == self.keys.options);
        match self.stage {
            Stage::Menu if back => self.close_options(),
            Stage::Menu => match letter.as_str() {
                "a" => self.option("add-to", ""),
                "q" => self.option("queue", ""),
                "n" => self.option("new", ""),
                _ => {}
            },
            _ if back => self.set_stage(Stage::Menu),
            Stage::Playlists => {
                let index = letter.parse::<usize>().ok().filter(|n| (1..=9).contains(n));
                if let Some(name) = index.and_then(|n| self.playlists.get(n - 1)).cloned() {
                    self.option("add", &name);
                }
            }
            Stage::Name if is(text, Key::Return) => {
                let name = self.window().get_playlist_name().trim().to_string();
                self.option("create", &name);
            }
            Stage::Name => return false,
        }
        true
    }

    /// Every key press comes here; returns whether it was ours (else the text field gets it).
    pub fn key(&mut self, text: &str, control: bool) -> bool {
        if control {
            match text {
                "+" | "=" => self.zoom_by(1.0),
                "-" => self.zoom_by(-1.0),
                _ => return false,
            }
            return true;
        }
        if self.help {
            if text == self.keys.help || is(text, Key::Escape) {
                self.help = false;
                self.changed();
            }
            return true;
        }
        if self.options.is_some() {
            return self.options_key(text);
        }
        let index = self.page();
        let mode = self.pages[index].mode;
        let (prompting, takes_text) = (mode != Mode::Idle, mode == Mode::Search);
        let k = &self.keys;
        let arrows =
            [(Key::UpArrow, (0, -1)), (Key::DownArrow, (0, 1)), (Key::LeftArrow, (-1, 0)), (Key::RightArrow, (1, 0))];
        let arrow = arrows.into_iter().find(|(key, _)| is(text, *key)).map(|(_, step)| step);
        let letter = [(&k.up, (0, -1)), (&k.down, (0, 1)), (&k.left, (-1, 0)), (&k.right, (1, 0))]
            .into_iter()
            .find(|(key, _)| !prompting && key.as_str() == text)
            .map(|(_, step)| step);
        let step = arrow.or(letter);
        let enter = is(text, Key::Return);
        if step.is_some() || enter {
            // A move key brings the focus back first; Enter then only does that.
            let was_active = std::mem::replace(&mut self.active, true);
            if !was_active {
                self.changed();
            }
            // The sort list takes letters only.
            if (!enter || was_active) && !(prompting && !takes_text) {
                match step {
                    Some((dx, dy)) => self.step(dx, dy),
                    None => self.play_highlighted(),
                }
            }
        } else if is(text, Key::Tab) || is(text, Key::Backtab) {
            // With the focus off, Tab only brings it back where it was.
            let two = self.window().get_has_song();
            let to = if two && self.active { 1 - self.focus } else { self.focus };
            self.active = true;
            self.set_focus(to);
        } else if !prompting && text == k.view {
            self.view = if self.view == View::Split { View::Single } else { View::Split };
            self.save();
            self.changed();
        } else if !prompting && text == k.help {
            self.help = true;
            self.changed();
        } else if (!prompting || takes_text) && text == k.options {
            self.open_options();
        } else if text == " " && !takes_text {
            self.send(Cmd::Toggle);
        } else if is(text, Key::Escape) {
            if prompting {
                self.set_mode(index, Mode::Idle);
            } else {
                self.active = false;
                self.changed();
            }
        } else if !prompting && (text == k.search || text == k.sort) {
            let mode = if text == k.search { Mode::Search } else { Mode::Sort };
            self.active = true;
            self.set_mode(index, mode);
        } else if mode == Mode::Sort && text.chars().count() == 1 {
            self.pick_sort(index, &text.to_lowercase());
        } else {
            return false;
        }
        true
    }

    /// The rows of the keybinds list.
    fn keybinds(&self) -> Vec<Detail> {
        let k = &self.keys;
        let upper = |key: &String| key.to_uppercase();
        [
            ("Search the albums or the songs", upper(&k.search)),
            ("Sort the albums or the songs", upper(&k.sort)),
            ("Options for the highlighted item (or the playing one)", upper(&k.options)),
            ("Switch the view (split / single)", upper(&k.view)),
            ("Show this list", upper(&k.help)),
            ("Up", upper(&k.up)),
            ("Down", upper(&k.down)),
            ("Left", upper(&k.left)),
            ("Right", upper(&k.right)),
            ("Play the selected", "Enter".into()),
            ("Play / pause", "Space".into()),
            ("Switch the focus (now playing / albums)", "Tab".into()),
            ("Close, then unfocus", "Esc".into()),
            ("Zoom in", "Ctrl +".into()),
            ("Zoom out", "Ctrl -".into()),
        ]
        .into_iter()
        .map(|(name, value)| Detail { name: name.into(), value: value.into() })
        .collect()
    }
}

/// The playbar's "elapsed / duration".
fn times(elapsed: f32, duration: f32) -> SharedString {
    format!("{} / {}", details::fmt_time(elapsed as f64), details::fmt_time(duration as f64)).into()
}

/// Whether a key event's text is the special key `key`.
fn is(text: &str, key: Key) -> bool {
    text.chars().eq(std::iter::once(char::from(key)))
}

/// A Slint model of `items`.
fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

/// Connects the window's callbacks to the app.
fn wire(window: &MainWindow) {
    window.on_cover(|path, pixels, _ready| covers::with(|c| c.get(&path, pixels as u32)).unwrap_or_default());
    window.on_key(|text, control| with(|a| a.key(&text, control)).unwrap_or(false));
    window.on_hovered(|page| {
        with(|a| a.hovered(page as usize));
    });
    // Reported from inside a layout pass, so act on it right after.
    window.on_columns_changed(|columns| {
        slint::Timer::single_shot(Default::default(), move || {
            with(|a| a.set_columns(columns as usize));
        });
    });
    window.on_search_edited(|page| {
        with(|a| a.search_edited(page as usize));
    });
    window.on_sort_picked(|page, letter| {
        with(|a| a.pick_sort(page as usize, &letter));
    });
    window.on_play_album(|dir| {
        with(|a| a.send(Cmd::PlayAlbum(a.files(&dir))));
    });
    window.on_play_song(|position| {
        with(|a| a.send(Cmd::PlayPos(position as u32)));
    });
    window.on_previous(|| {
        with(|a| a.send(Cmd::Prev));
    });
    window.on_toggle(|| {
        with(|a| a.send(Cmd::Toggle));
    });
    window.on_next(|| {
        with(|a| a.send(Cmd::Next));
    });
    window.on_seek(|seconds| {
        with(|a| a.send(Cmd::Seek(seconds as f64)));
    });
    window.on_preview(|seconds| {
        with(|a| {
            let window = a.window();
            window.set_time(times(seconds, window.get_duration()));
        });
    });
    window.on_rescaled(|| {
        with(App::rescaled);
    });
    window.on_switch_focus(|| {
        with(|a| a.set_focus(1 - a.focus));
    });
    window.on_option(|action, name| {
        with(|a| a.option(&action, &name));
    });
    window.on_close_help(|| {
        with(|a| {
            a.help = false;
            a.changed();
        });
    });
}
