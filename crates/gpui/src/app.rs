//! The window's one view: the albums grid, Now playing and the playbar, and what the keys do to them.
//! State lives here (focus, view, highlights); the pieces are drawn by `grid`, `now_playing` and `playbar`.

use crate::{
    covers::Covers,
    keys::{self, *},
    page::{Mode, Page},
};
use gpui::{
    App as Cx, AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _, IntoElement,
    KeyContext, ParentElement as _, Render, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::{
    ActiveTheme as _,
    input::InputState,
    slider::{SliderEvent, SliderState},
};
use mpdgrid_core::{
    backend::Backend,
    config::Config,
    library::{self, Album, Sort as Order},
    options::{Options as Choices, Stage},
    player::{Cmd, Status, Track},
    state::{self, State},
    view::{Direction, Focus, View},
};
use std::sync::Arc;

/// The page margin, and the gap between covers.
pub const MARGIN: f32 = 15.0;

/// What the backend had when the frame began.
#[derive(Default)]
pub struct Snap {
    pub albums: Arc<Vec<Album>>,
    pub queue: Vec<Track>,
    pub status: Option<Status>,
    pub error: Option<String>,
}

impl Snap {
    /// The song that is playing.
    pub fn playing(&self) -> Option<usize> {
        self.status.as_ref().and_then(|s| s.song).filter(|&p| p < self.queue.len())
    }
}

/// The root view.
pub struct App {
    pub backend: Backend,
    pub covers: Covers,
    pub snap: Snap,
    pub view: View,
    pub focus: Focus,
    pub albums: Page,
    pub queue: Page,
    pub help: bool,
    /// The options of an item, while they are open, and the field for a new playlist's name.
    pub options: Option<Choices>,
    pub name: Entity<InputState>,
    pub seek: Entity<SliderState>,
    /// The slider is being dragged: the status must not move it.
    pub seeking: bool,
    pub handle: FocusHandle,
    /// What the keys and the pointer may do, from the config.
    pub config: Config,
    /// The columns of the grid and its cell size as last laid out (the keys move by columns).
    pub cols: usize,
    pub cell: f32,
    /// The albums in the sort order picked, and what that was made for.
    order: Vec<usize>,
    order_for: (usize, char, bool, u64),
    seed: u64,
    /// What the pages show now: positions in the album order, and in the queue.
    pub shown_albums: Vec<usize>,
    pub shown_queue: Vec<usize>,
}

impl App {
    /// `woken` receives a message whenever the backend or the covers have something new.
    pub fn new(
        backend: Backend,
        covers: Covers,
        config: Config,
        saved: State,
        woken: async_channel::Receiver<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn(async move |this, cx| {
            while woken.recv().await.is_ok() {
                while woken.try_recv().is_ok() {}
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        let seek = cx.new(|_| SliderState::new().min(0.0).max(1.0).step(1.0));
        cx.subscribe(&seek, |this: &mut Self, _, event: &SliderEvent, cx| match event {
            SliderEvent::Change(_) => this.seeking = true,
            SliderEvent::Release(value) => {
                this.seeking = false;
                this.backend.send(Cmd::Seek(value.end() as f64));
                cx.notify();
            }
        })
        .detach();
        let handle = cx.focus_handle();
        window.focus(&handle, cx);
        Self {
            backend,
            covers,
            snap: Snap::default(),
            view: saved.view.unwrap_or(View::Split),
            focus: Focus::Albums,
            albums: Page::new('a', window, cx),
            queue: Page::new('n', window, cx),
            help: false,
            options: None,
            name: cx.new(|cx| InputState::new(window, cx).placeholder("New playlist name")),
            seek,
            seeking: false,
            handle,
            config,
            cols: 1,
            cell: 180.0,
            order: Vec::new(),
            order_for: (usize::MAX, 'a', false, 0),
            seed: library::seed(),
            shown_albums: Vec::new(),
            shown_queue: Vec::new(),
        }
    }

    /// Takes what the backend has published, and works out what the pages show.
    pub fn sync(&mut self, cx: &Cx) {
        {
            let s = self.backend.shared.lock().unwrap();
            self.snap = Snap {
                albums: s.albums.clone(),
                queue: s.queue.clone(),
                status: s.status.clone(),
                error: s.error.clone(),
            };
        }
        let key = (self.snap.albums.len(), self.albums.sort, self.albums.invert, self.seed);
        if self.order_for != key {
            let sort = Order::from_key(key.1).unwrap_or(Order::Artist);
            self.order = sort.order(&self.snap.albums, key.2, key.3);
            self.order_for = key;
        }
        let albums = &self.snap.albums;
        let order = &self.order;
        self.shown_albums = self
            .albums
            .shown(cx, order.iter().map(|&i| albums[i].search.as_str()))
            .into_iter()
            .map(|j| order[j])
            .collect();
        self.shown_queue = self.queue.shown(cx, self.snap.queue.iter().map(Track::haystack));
        // Only the albums exist without a song.
        if self.snap.playing().is_none() {
            self.focus = Focus::Albums;
        }
    }

    /// The page with the focus.
    pub fn page(&mut self) -> &mut Page {
        match self.focus {
            Focus::Albums => &mut self.albums,
            Focus::NowPlaying => &mut self.queue,
        }
    }

    /// How many items the focused page shows, and how many are in a row.
    fn extent(&self) -> (usize, usize) {
        match self.focus {
            Focus::Albums => (self.shown_albums.len(), self.cols.max(1)),
            Focus::NowPlaying => (self.shown_queue.len(), 1),
        }
    }

    /// Highlights position `sel` of the focused page and scrolls to it.
    fn select(&mut self, sel: usize, cx: &mut Context<Self>) {
        let row = sel / self.extent().1;
        let page = self.page();
        page.sel = Some(sel);
        page.scroll.scroll_to_item(row, gpui::ScrollStrategy::Nearest);
        cx.notify();
    }

    /// The arrows and the motion keys: the highlight moves, or comes back (in Now playing on the playing song).
    fn step(&mut self, way: Direction, cx: &mut Context<Self>) {
        let (count, cols) = self.extent();
        if count == 0 {
            return;
        }
        let (dx, dy) = way.step();
        let focus = self.focus;
        let sel = match self.page().sel {
            Some(i) => (i as i32 + dx + dy * cols as i32).clamp(0, count as i32 - 1) as usize,
            None if focus == Focus::NowPlaying => {
                let playing = self.snap.playing();
                self.shown_queue.iter().position(|&s| Some(s) == playing).unwrap_or(0)
            }
            None => 0,
        };
        self.select(sel, cx);
    }

    /// The pointer is over an item: it takes the focus and the highlight.
    pub fn point(&mut self, focus: Focus, sel: usize, cx: &mut Context<Self>) {
        if !self.config.mouse_focus || self.page().mode == Mode::Search && focus != self.focus {
            return;
        }
        if (self.focus, self.page().sel) != (focus, Some(sel)) {
            self.focus = focus;
            self.page().sel = Some(sel);
            cx.notify();
        }
    }

    /// Plays the highlighted item (Enter, a click).
    pub fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.options.is_some() {
            return self.options_submit(window, cx);
        }
        let Some(sel) = self.page().sel else { return };
        match self.focus {
            Focus::Albums => {
                let album = self.shown_albums.get(sel).map(|&i| self.snap.albums[i].files.clone());
                album.into_iter().for_each(|files| self.backend.send(Cmd::PlayAlbum(files)));
                // The queue is the album now, in number order.
                (self.queue.sort, self.queue.invert) = ('n', false);
            }
            Focus::NowPlaying => {
                self.shown_queue.get(sel).into_iter().for_each(|&song| self.backend.send(Cmd::PlayPos(song as u32)));
            }
        }
        if self.page().mode != Mode::Idle {
            self.close(window, cx);
        }
    }

    /// Closes what is open above the focused list, and gives the keyboard back to the window.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page().close(window, cx);
        window.focus(&self.handle, cx);
        cx.notify();
    }

    /// Esc: leaves a field being typed in, else closes what is open, else drops the highlight.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = self.page().search.clone();
        let typing = search.read(cx).focus_handle(cx).is_focused(window);
        if self.help {
            self.help = false;
        } else if self.options.is_some() {
            return self.options_back(window, cx);
        } else if typing {
            window.focus(&self.handle, cx);
        } else if self.page().mode != Mode::Idle {
            self.close(window, cx);
        } else {
            self.page().sel = None;
        }
        cx.notify();
    }

    /// A sort letter picked in the sort list of the focused page.
    pub fn pick(&mut self, letter: char, window: &mut Window, cx: &mut Context<Self>) {
        if self.options.is_some() {
            return self.options_pick(letter, window, cx);
        }
        match self.focus {
            Focus::Albums if Order::from_key(letter).is_some() => {
                // Picking a new sort turns Invert off, and a random one reshuffles.
                (self.albums.sort, self.albums.invert) = (letter, false);
                self.seed = library::seed();
            }
            Focus::Albums if letter == 'i' => self.albums.invert ^= true,
            Focus::NowPlaying => {
                let queue = &self.snap.queue;
                let Some(ids) = library::queue_order(letter, queue, self.snap.playing()) else { return };
                self.backend.send(Cmd::Order(ids));
                match letter {
                    'i' => self.queue.invert ^= true,
                    _ => (self.queue.sort, self.queue.invert) = (letter, false),
                }
            }
            _ => return,
        }
        self.close(window, cx);
        self.page().sel = None;
        self.page().scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
    }

    /// Opens the search field or the sort list of the focused page.
    fn open(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.page();
        page.mode = mode;
        if mode == Mode::Search {
            let search = page.search.clone();
            search.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.handle, cx);
        }
        cx.notify();
    }

    /// Focuses the other page, or the page that way.
    pub fn go(&mut self, focus: Focus, cx: &mut Context<Self>) {
        if self.snap.playing().is_some() {
            self.focus = focus;
            cx.notify();
        }
    }

    /// Seeks relative to the playing position.
    fn seek_by(&self, secs: f64) {
        if let Some(s) = &self.snap.status {
            self.backend.send(Cmd::Seek((s.elapsed.as_secs_f64() + secs).max(0.0)));
        }
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync(cx);
        let playing = self.snap.playing().is_some();
        let size = window.viewport_size();
        let (w, h) = (size.width.as_f32(), size.height.as_f32());
        let split = self.view == View::Split && playing;
        let wide = w > h;
        // The part of the window the pages share; Now playing takes up to half of it.
        let body_h = h - if playing { crate::playbar::HEIGHT } else { 0.0 };
        let np = if wide { (w / 2.0).min((body_h * 0.62).max(300.0)) } else { body_h / 2.0 };
        let albums_w = w - 2.0 * MARGIN - if split && wide { np } else { 0.0 };
        // The options and the keybinds take Now playing's place, or the whole window when it is not shown beside the albums.
        let pane = self.options.is_some() || self.help;
        let show_np = pane || playing && (split || self.focus == Focus::NowPlaying);
        let show_albums = !(pane && !split) && (!playing || split || self.focus == Focus::Albums);
        let mut context = KeyContext::default();
        context.add(keys::CONTEXT);
        let name_step = self.options.as_ref().is_some_and(|o| o.stage == Stage::Name);
        if self.page().mode == Mode::Sort && self.options.is_none() || self.options.is_some() && !name_step {
            context.add("Choosing");
        }
        let (right, bottom) = (self.config.now_playing_right, self.config.now_playing_bottom);
        let np_first = if wide { !right } else { !bottom };

        let albums = show_albums.then(|| self.albums_page(albums_w, window, cx));
        let (bg, fg) = (cx.theme().background, cx.theme().foreground);
        let (pw, ph) = if wide && split {
            (np, body_h - 2.0 * MARGIN)
        } else {
            (w - 2.0 * MARGIN, if split { np } else { body_h - 2.0 * MARGIN })
        };
        let np_page = show_np.then(|| match (self.options.is_some(), self.help) {
            (true, _) => self.options_pane(pw, ph, cx),
            (_, true) => self.help_pane(pw, ph, cx),
            _ => self.now_playing_page(pw, ph, cx),
        });
        div()
            .id("root")
            .key_context(context)
            .track_focus(&self.handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(fg)
            .on_action(cx.listener(|this, m: &Move, _, cx| {
                let way = Direction::ALL[m.way];
                if !m.focus {
                    this.step(way, cx)
                } else {
                    this.go(if way.is_backward() { Focus::NowPlaying } else { Focus::Albums }, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.cancel(window, cx)))
            .on_action(cx.listener(|this, _: &Search, window, cx| this.open(Mode::Search, window, cx)))
            .on_action(cx.listener(|this, _: &Sort, window, cx| match this.page().mode {
                Mode::Sort => this.close(window, cx),
                _ => this.open(Mode::Sort, window, cx),
            }))
            .on_action(cx.listener(|this, p: &Pick, window, cx| this.pick(p.letter, window, cx)))
            .on_action(cx.listener(|this, _: &Help, _, cx| {
                this.help ^= true;
                this.options = None;
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &Options, window, cx| this.toggle_options(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleView, _, cx| {
                this.view = this.view.toggled();
                state::save(&State { view: Some(this.view), ..Default::default() });
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &PlayPause, _, _| this.backend.send(Cmd::Toggle)))
            .on_action(cx.listener(|this, _: &Next, _, _| this.backend.send(Cmd::Next)))
            .on_action(cx.listener(|this, _: &Previous, _, _| this.backend.send(Cmd::Prev)))
            .on_action(cx.listener(|this, _: &SeekBack, _, _| this.seek_by(-5.0)))
            .on_action(cx.listener(|this, _: &SeekForward, _, _| this.seek_by(5.0)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .map(|d| match (wide, np_first) {
                        (true, true) => d.flex_row(),
                        (true, false) => d.flex_row_reverse(),
                        (false, true) => d.flex_col(),
                        (false, false) => d.flex_col_reverse(),
                    })
                    .p(px(MARGIN))
                    .gap(px(MARGIN))
                    .children(np_page)
                    .children(albums),
            )
            .when(playing, |d| d.child(self.playbar(window, cx)))
    }
}
