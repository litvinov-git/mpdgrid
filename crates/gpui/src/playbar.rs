//! The playbar under both pages: the progress line on top, then the buttons, the song and the time.

use crate::app::{App, MARGIN};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::{
    ActiveTheme as _, Icon,
    button::{Button, ButtonVariants as _},
    slider::Slider,
};
use gpui_kit_assets::IconName;
use mpdgrid_core::player::{Cmd, Playback, fmt_time};

/// The bar's height, progress line included.
pub const HEIGHT: f32 = 52.0;

impl App {
    /// The bar for the current song.
    pub fn playbar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let status = self.snap.status.clone().unwrap_or_default();
        let song = self.snap.playing().map(|p| self.snap.queue[p].clone()).unwrap_or_default();
        let (elapsed, total) = (status.elapsed.as_secs_f32(), status.duration.as_secs_f32());
        if !self.seeking {
            self.seek.update(cx, |slider, cx| {
                slider.set_max(total.max(1.0), window, cx);
                slider.set_value(elapsed, window, cx);
            });
        }
        let name = match &song.artist {
            Some(artist) => format!("{} — {artist}", song.name()),
            None => song.name().to_string(),
        };
        let time = format!("{} / {}", fmt_time(elapsed as f64), fmt_time(total as f64));
        let muted = cx.theme().muted_foreground;
        let playing = status.playback == Playback::Playing;
        let button = |id: &'static str, icon: IconName, tip: &'static str, cmd: fn() -> Cmd, cx: &mut Context<Self>| {
            Button::new(id)
                .ghost()
                .icon(Icon::new(icon))
                .tooltip(tip)
                .on_click(cx.listener(move |this, _, _, _| this.backend.send(cmd())))
        };
        div()
            .w_full()
            .h(px(HEIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .child(div().h(px(6.0)).child(Slider::new(&self.seek).horizontal()))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .px(px(MARGIN))
                    .gap_2()
                    .child(button("prev", IconName::SkipBack, "Previous", || Cmd::Prev, cx))
                    .child(if playing {
                        button("play", IconName::Pause, "Pause", || Cmd::Toggle, cx)
                    } else {
                        button("play", IconName::Play, "Play", || Cmd::Toggle, cx)
                    })
                    .child(button("next", IconName::SkipForward, "Next", || Cmd::Next, cx))
                    .child(
                        div()
                            .id("song")
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let other = this.focus.toggled();
                                this.go(other, cx)
                            }))
                            .child(name),
                    )
                    .child(div().text_color(muted).child(time)),
            )
            .into_any_element()
    }
}
