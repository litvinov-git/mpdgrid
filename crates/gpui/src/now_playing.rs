//! The Now playing page: the playing album's cover, its title and artist, and the queue.

use crate::{app::App, guide::Entry, page::Mode};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, img, prelude::FluentBuilder as _, px,
    uniform_list,
};
use gpui_component::ActiveTheme as _;
use mpdgrid_core::{covers::Cover, library, player::fmt_time, view::Focus};
use std::ops::Range;

impl App {
    /// The page, `width` by `height` points: the cover on top, then the heading and the songs.
    pub fn now_playing_page(&mut self, width: f32, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let song = self.snap.playing().map(|p| self.snap.queue[p].clone()).unwrap_or_default();
        let cover = library::cover_of(&self.snap.albums, &song);
        let sorts = [('n', "number"), ('r', "random"), ('i', "invert")].map(|(c, name)| {
            Entry::new(c, name, if c == 'i' { self.queue.invert } else { c == self.queue.sort && !self.queue.invert })
        });
        let controls = self.controls(Focus::NowPlaying, sorts.into(), cx);
        let rows = self.shown_queue.len();
        let songs = uniform_list(
            "queue",
            rows,
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range.map(|pos| this.song_row(pos, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.queue.scroll)
        .w_full()
        .flex_1()
        .into_any_element();
        let album = song.tag("Album").unwrap_or("").to_string();
        self.cover_page(width, height, &cover, album, song.artist.clone().unwrap_or_default(), controls, songs, cx)
    }

    /// The layout of Now playing and of the panes that take its place: the cover, a title and subtitle, something
    /// between (a search field, a key guide) and the body.
    #[allow(clippy::too_many_arguments)]
    pub fn cover_page(
        &mut self,
        width: f32,
        height: f32,
        cover: &Cover,
        title: String,
        subtitle: String,
        middle: AnyElement,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let side = width.min(height * 0.5).floor();
        let picture = self.covers.get(cover, if side > 256.0 { 512 } else { 256 });
        let theme = cx.theme();
        let (placeholder, muted) = (theme.muted, theme.muted_foreground);
        div()
            .w(px(width))
            .h(px(height))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .size(px(side))
                    .flex_none()
                    .bg(placeholder)
                    .when_some(picture, |d, p| d.child(img(p).size_full().object_fit(ObjectFit::Cover))),
            )
            .child(
                div()
                    .w_full()
                    .py(px(8.0))
                    .text_center()
                    .child(div().truncate().text_lg().font_weight(gpui::FontWeight::SEMIBOLD).child(title))
                    .child(div().truncate().text_color(muted).child(subtitle)),
            )
            .child(div().w_full().child(middle))
            .child(body)
            .into_any_element()
    }

    /// One song of the queue: number, title and duration. The playing song has its own background.
    fn song_row(&mut self, pos: usize, cx: &mut Context<Self>) -> AnyElement {
        let song = self.shown_queue[pos];
        let track = &self.snap.queue[song];
        let (title, length) =
            (track.name().to_string(), track.duration.map_or(String::new(), |d| fmt_time(d.as_secs_f64())));
        let playing = self.snap.playing() == Some(song);
        let lit = self.focus == Focus::NowPlaying && self.queue.sel == Some(pos) && self.queue.mode != Mode::Sort;
        let theme = cx.theme();
        let (active, hover, muted) = (theme.list_active, theme.list_hover, theme.muted_foreground);
        div()
            .id(("song", pos))
            .w_full()
            .h(px(28.0))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(playing, |d| d.bg(active))
            .when(lit, |d| d.bg(hover))
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.point(Focus::NowPlaying, pos, cx)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.point(Focus::NowPlaying, pos, cx);
                this.confirm(window, cx);
            }))
            .child(div().w(px(32.0)).text_color(muted).child((song + 1).to_string()))
            .child(div().flex_1().truncate().when(!playing, |d| d.opacity(0.8)).child(title))
            .child(div().text_color(muted).child(length))
            .into_any_element()
    }
}
