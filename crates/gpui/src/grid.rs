//! The albums page: a grid of covers, one `uniform_list` row at a time, with the search field or sort list above it.

use crate::{app::App, guide::Entry, page::Mode};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px,
    uniform_list,
};
use gpui_component::{ActiveTheme as _, Icon, input::Input};
use gpui_kit_assets::IconName;
use mpdgrid_core::{library::Sort as Order, view::Focus};
use std::ops::Range;

/// The gap between covers, the narrowest cover, and the room for the two lines under one.
const GAP: f32 = 8.0;
const NARROWEST: f32 = 180.0;
const TEXT: f32 = 48.0;

impl App {
    /// The grid for a page `width` wide: as many columns as fit, covers stretched to fill the row.
    pub fn albums_page(&mut self, width: f32, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let cols = (((width + GAP) / (NARROWEST + GAP)).floor() as usize).max(1);
        let cell = ((width - GAP * (cols - 1) as f32) / cols as f32).floor();
        (self.cols, self.cell) = (cols, cell);
        let rows = self.shown_albums.len().div_ceil(cols);
        let error = self.snap.error.clone().map(|e| div().text_color(cx.theme().danger).child(e));
        let sorts = Order::ALL.iter().map(|s| Entry::new(s.key(), s.label(), s.key() == self.albums.sort));
        let sorts = sorts.chain([Entry::new('i', "invert", self.albums.invert)]).collect();
        let controls = self.controls(Focus::Albums, sorts, cx);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .children(error)
            .child(controls)
            .child(
                uniform_list(
                    "albums",
                    rows,
                    cx.processor(move |this, range: Range<usize>, _, cx| {
                        range.map(|row| this.album_row(row, cols, cell, cx)).collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.albums.scroll)
                .flex_1(),
            )
            .into_any_element()
    }

    /// One row of the grid.
    fn album_row(&mut self, row: usize, cols: usize, cell: f32, cx: &mut Context<Self>) -> AnyElement {
        let mut cells = Vec::new();
        for pos in row * cols..((row + 1) * cols).min(self.shown_albums.len()) {
            cells.push(self.album(pos, cell, cx));
        }
        div().flex().flex_none().gap(px(GAP)).h(px(cell + TEXT + GAP)).children(cells).into_any_element()
    }

    /// One album: its cover, and its name and artist under it.
    fn album(&mut self, pos: usize, cell: f32, cx: &mut Context<Self>) -> AnyElement {
        let album = &self.snap.albums[self.shown_albums[pos]];
        let (name, artist) = (album.name.clone(), album.artist.clone());
        let by = if album.year.is_empty() { artist } else { format!("{artist} · {}", album.year) };
        let size = if cell > 256.0 { 512 } else { 256 };
        let picture = self.covers.get(&album.cover, size);
        let lit = self.focus == Focus::Albums && self.albums.sel == Some(pos) && self.albums.mode != Mode::Sort;
        let theme = cx.theme();
        let (placeholder, outline, muted) = (theme.muted, theme.list_hover, theme.muted_foreground);
        div()
            .id(("album", pos))
            .w(px(cell))
            .flex_none()
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.point(Focus::Albums, pos, cx)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.point(Focus::Albums, pos, cx);
                this.confirm(window, cx);
            }))
            .child(
                div()
                    .size(px(cell))
                    .bg(placeholder)
                    .when_some(picture, |d, picture| d.child(img(picture).size_full().object_fit(ObjectFit::Cover)))
                    .when(lit, |d| d.border_2().border_color(outline)),
            )
            .child(
                div()
                    .h(px(TEXT))
                    .pt(px(6.0))
                    .child(div().truncate().child(name))
                    .child(div().truncate().text_color(muted).child(by)),
            )
            .into_any_element()
    }

    /// What is open above a list: the search field, or the key guide of the sort list.
    pub fn controls(&mut self, focus: Focus, sorts: Vec<Entry>, cx: &mut Context<Self>) -> AnyElement {
        let page = if focus == Focus::Albums { &self.albums } else { &self.queue };
        match page.mode {
            Mode::Idle => div().into_any_element(),
            Mode::Search => div()
                .h(px(28.0))
                .child(Input::new(&page.search).appearance(false).prefix(Icon::new(IconName::Search)))
                .into_any_element(),
            Mode::Sort => self.guide(sorts, true, cx),
        }
    }
}
