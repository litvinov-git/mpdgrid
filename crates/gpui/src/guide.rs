//! The key guide shared by the sort lists and the options: one centred line of names, each with its key underlined.

use crate::app::App;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, div, prelude::FluentBuilder as _, px,
};
use gpui_component::ActiveTheme as _;

/// One entry: the key that picks it, its name, and whether it is the current choice.
pub struct Entry {
    pub key: char,
    pub name: String,
    pub current: bool,
}

impl Entry {
    pub fn new(key: char, name: impl Into<String>, current: bool) -> Self {
        Self { key, name: name.into(), current }
    }
}

impl App {
    /// The entries as a wrapping, centred line. In a `choice` (the sorts) the current one is underlined as a whole and
    /// the others are dimmed. A click does what the key does.
    pub fn guide(&self, entries: Vec<Entry>, choice: bool, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .items_center()
            .gap_x(px(20.0))
            .min_h(px(28.0))
            .children(entries.into_iter().map(|Entry { key, name, current }| {
                // The key is the first letter of the name, or else written before it.
                let first = name.chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&key));
                let (head, rest) = if first { name.split_at(1) } else { ("", name.as_str()) };
                let label = div()
                    .flex()
                    .when(first, |d| d.child(div().underline().child(head.to_uppercase())))
                    .when(!first, |d| d.child(div().underline().child(key.to_string())).child(" "))
                    .child(rest.to_string());
                div()
                    .id(("guide", key as usize))
                    .cursor_pointer()
                    .when(choice && current, |d| d.underline())
                    .when(choice && !current, |d| d.text_color(muted))
                    .on_click(cx.listener(move |this, _, window, cx| this.pick(key, window, cx)))
                    .child(label)
            }))
            .into_any_element()
    }
}
