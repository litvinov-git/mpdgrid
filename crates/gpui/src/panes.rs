//! The two panes that take Now playing's place: the options of an item, and the list of keybinds. The steps and the
//! facts about the item are the core's (`mpdgrid_core::options`); this draws them and carries them out.

use crate::{app::App, guide::Entry};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, input::Input};
use mpdgrid_core::{
    options::{self, MENU, Options, Stage, Step, Target, capitalized},
    view::Focus,
};

impl App {
    /// The options key: opens the options of the highlighted item (or the playing one), or steps back.
    pub fn toggle_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.help = false;
        if self.options.is_some() {
            return self.options_back(window, cx);
        }
        let sel = self.page().sel;
        let (albums, queue) = (&self.snap.albums, &self.snap.queue);
        let playing = self.snap.playing().map(|p| &queue[p]);
        let album = match self.focus {
            Focus::Albums => sel.and_then(|p| self.shown_albums.get(p)).map(|&i| albums[i].dir.clone()),
            Focus::NowPlaying => None,
        };
        let song = sel.and_then(|p| self.shown_queue.get(p)).map(|&i| queue[i].file.clone());
        let target = match self.focus {
            Focus::Albums => album.or_else(|| playing.map(|t| t.dir().to_string())).map(Target::Album),
            Focus::NowPlaying => song.or_else(|| playing.map(|t| t.file.clone())).map(Target::Song),
        };
        if let Some(target) = target {
            self.options = Some(Options::new(target));
            cx.notify();
        }
    }

    /// Esc: back one step, or close.
    pub fn options_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.options.as_mut().map(Options::back);
        self.options_step(step, window, cx);
    }

    /// Enter in the name field: make the playlist.
    pub fn options_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().to_string();
        let step = self.options.as_mut().map(|o| {
            o.name = name;
            o.submit()
        });
        self.options_step(step, window, cx);
    }

    /// A letter or digit picked in the menu or the playlists.
    pub fn options_pick(&mut self, letter: char, window: &mut Window, cx: &mut Context<Self>) {
        let playlists = self.backend.shared.lock().unwrap().playlists.clone();
        let step = self.options.as_mut().map(|o| o.pick(&letter.to_string(), &playlists));
        self.options_step(step, window, cx);
    }

    /// What a step did: the keyboard goes to the name field, or the action is run and the options close.
    fn options_step(&mut self, step: Option<Step>, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            Some(Step::Do(action)) => {
                if let Some(o) = self.options.take() {
                    action.run(&o.target, &self.snap.albums, &self.backend);
                }
                self.name.update(cx, |name, cx| name.set_value("", window, cx));
                window.focus(&self.handle, cx);
            }
            Some(Step::Close) => {
                self.options = None;
                window.focus(&self.handle, cx);
            }
            Some(Step::Stay) => match self.options.as_ref().map(|o| o.stage) {
                Some(Stage::Name) => self.name.update(cx, |name, cx| name.focus(window, cx)),
                _ => window.focus(&self.handle, cx),
            },
            None => {}
        }
        cx.notify();
    }

    /// The options pane: cover and heading like Now playing, then this step's choices, then the details.
    pub fn options_pane(&mut self, width: f32, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(o) = &self.options else { return div().into_any_element() };
        let (stage, target) = (o.stage, o.target.clone());
        let item = options::item(&target, &self.snap.albums, &self.snap.queue);
        let playlists = self.backend.shared.lock().unwrap().playlists.clone();
        let middle = match stage {
            Stage::Menu => self.guide(
                MENU.map(|(key, name)| Entry::new(key.chars().next().unwrap(), capitalized(name), false)).into(),
                false,
                cx,
            ),
            Stage::Playlists if playlists.is_empty() => {
                div().text_center().text_color(cx.theme().muted_foreground).child("No playlists yet").into_any_element()
            }
            Stage::Playlists => {
                let entries =
                    playlists.iter().take(9).zip('1'..).map(|(name, digit)| Entry::new(digit, name.clone(), false));
                self.guide(entries.collect(), false, cx)
            }
            Stage::Name => div().h(px(28.0)).child(Input::new(&self.name).appearance(false)).into_any_element(),
        };
        let body = self.details(item.details, cx);
        let (title, subtitle) = (item.title, item.subtitle);
        self.cover_page(width, height, &item.cover, title, subtitle, middle, body, cx)
    }

    /// The keybinds pane: the action on the left and its key at the right.
    pub fn help_pane(&mut self, width: f32, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.config.keys.guide().into_iter().map(|(key, what)| (what.to_string(), key)).collect();
        let list = self.details(rows, cx);
        div().w(px(width)).h(px(height)).flex_none().flex().flex_col().child(list).into_any_element()
    }

    /// Rows of a muted name and its value, scrolling.
    fn details(&self, rows: Vec<(String, String)>, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        div()
            .id("details")
            .w_full()
            .flex_1()
            .overflow_y_scroll()
            .children(rows.into_iter().filter(|(_, value)| !value.is_empty()).map(|(name, value)| {
                div()
                    .flex()
                    .gap_2()
                    .h(px(28.0))
                    .items_center()
                    .child(div().w(px(112.0)).flex_none().text_color(muted).truncate().child(name))
                    .child(div().flex_1().truncate().child(value))
            }))
            .into_any_element()
    }
}
