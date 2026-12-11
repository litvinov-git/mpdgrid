//! What the albums and the queue have in common: a highlighted item, a search field and a sort list.

use gpui::{App, AppContext as _, Entity, UniformListScrollHandle, Window};
use gpui_component::input::InputState;
use mpdgrid_core::library;

/// What is open above a list.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Idle,
    /// The search field; `typing` says whether it has the keyboard.
    Search,
    Sort,
}

/// One page's own state.
pub struct Page {
    pub mode: Mode,
    pub search: Entity<InputState>,
    /// The highlighted position in what is shown; `None` while nothing is highlighted.
    pub sel: Option<usize>,
    pub scroll: UniformListScrollHandle,
    /// The letter of the last sort picked, and whether the order is inverted.
    pub sort: char,
    pub invert: bool,
}

impl Page {
    pub fn new(sort: char, window: &mut Window, cx: &mut App) -> Self {
        Self {
            mode: Mode::Idle,
            search: cx.new(|cx| InputState::new(window, cx)),
            sel: None,
            scroll: UniformListScrollHandle::new(),
            sort,
            invert: false,
        }
    }

    /// What was typed in the search field, while it is open.
    pub fn query(&self, cx: &App) -> String {
        if self.mode == Mode::Search { self.search.read(cx).value().to_string() } else { String::new() }
    }

    /// The items to show, as indices into the page's own order: the matches of the search, best first, or all of them.
    pub fn shown<S: AsRef<str>>(&self, cx: &App, items: impl ExactSizeIterator<Item = S>) -> Vec<usize> {
        let query = self.query(cx);
        if query.is_empty() { (0..items.len()).collect() } else { library::fuzzy(items, &query) }
    }

    /// Closes the search or the sort list and forgets what was typed.
    pub fn close(&mut self, window: &mut Window, cx: &mut App) {
        self.mode = Mode::Idle;
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
    }
}
