//! What the album grid and the queue have in common: the search field and the sort list, drawn in place above the
//! items and driven by single keys.

use super::options::Target;
use super::widgets::{Entry, field, guide};
use crate::{config::Keys, keyboard, library, view::Nav};
use egui::{Align, Event, Id, Key, Response, Ui};
use fastframe_ui::{Input, VirtualList};

/// Which prompt is open above the list.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Neither: the keys move and act.
    Idle,
    /// The search field is open and takes the typed characters.
    Search,
    /// The sort guide is open and takes one letter.
    Sort,
}

/// The sort letter that flips (reverses) the current order, on either page.
pub const FLIP: char = 'f';

/// What an event did that its page has to carry out.
pub enum Out {
    /// Nothing: the prompt dealt with it, or it was not for the prompt.
    None,
    /// A letter in the sort list.
    Sort(char),
}

/// The state both pages share: which prompt is open, the search text, the highlighted item and the moves waiting.
pub struct Prompt {
    pub mode: Mode,
    pub query: String,
    /// The search field has just opened and takes the keyboard next frame.
    focus: bool,
    /// The highlighted item (while searching, 0 is the best match).
    pub selected: usize,
    /// Whether the page has a highlighted item at all: Esc drops it, a move key or the search brings one back.
    pub item: bool,
    /// The moves not applied yet, as (columns, rows).
    steps: (i32, i32),
    /// Enter was pressed and the page has not played the item yet.
    enter: bool,
    /// The list changed under the highlight (a new search): scroll back to the top.
    pub top: bool,
    /// Scroll the highlight into view this frame.
    pub reveal: bool,
    /// The options key was pressed: the page says which item they are for on its next frame.
    want_options: bool,
    /// The item the options were asked for, to be taken by the app.
    target: Option<Target>,
}

impl Default for Prompt {
    /// Nothing open, the highlight on the first item.
    fn default() -> Self {
        Self {
            mode: Mode::Idle,
            query: String::new(),
            focus: false,
            selected: 0,
            item: false,
            steps: (0, 0),
            enter: false,
            top: false,
            reveal: false,
            want_options: false,
            target: None,
        }
    }
}

impl Prompt {
    /// The search field or the sort list is open and takes the typed characters.
    pub fn prompting(&self) -> bool {
        self.mode != Mode::Idle
    }

    /// The search field has the keyboard.
    pub fn takes_text(&self) -> bool {
        self.mode == Mode::Search
    }

    /// Records a move or Enter; the page applies them in `frame`.
    pub fn nav(&mut self, nav: Nav) {
        match nav {
            Nav::Left => self.steps.0 -= 1,
            Nav::Right => self.steps.0 += 1,
            Nav::Up => self.steps.1 -= 1,
            Nav::Down => self.steps.1 += 1,
            Nav::Enter => self.enter = true,
        }
    }

    /// The pointer moving over item `i` highlights it, as a move key would. Only when it moves, so a list scrolled by
    /// the keys under a resting pointer keeps the keys' highlight.
    pub fn point(&mut self, pointed: bool, over: &Response, i: usize) {
        if pointed && over.hovered() && (self.selected, self.item) != (i, true) {
            (self.selected, self.item) = (i, true);
            over.ctx.request_repaint();
        }
    }

    /// Asks for the options of the highlighted item (or, with nothing highlighted, the playing one).
    pub fn ask_options(&mut self) {
        self.want_options = true;
    }

    /// Answers an options request: the highlighted item's when the page has the keyboard, else the playing one's. A
    /// search closes: the options take over from it.
    pub fn answer_options(
        &mut self,
        focused: bool,
        highlighted: impl FnOnce() -> Option<Target>,
        playing: impl FnOnce() -> Option<Target>,
    ) {
        if std::mem::take(&mut self.want_options) {
            self.target = if focused { highlighted() } else { playing() };
            if self.target.is_some() {
                self.close_if_searching();
            }
        }
    }

    /// The item the options were asked for, once its page has found it.
    pub fn take_target(&mut self) -> Option<Target> {
        self.target.take()
    }

    /// The keys that open and close the prompts. Sort letters go back to the page.
    pub fn handle(&mut self, event: &Event, keys: &Keys) -> Out {
        let pressed = |k: Key| matches!(event, Event::Key { key, pressed: true, .. } if *key == k);
        match self.mode {
            Mode::Idle if keyboard::bound(event, &keys.search) => {
                self.mode = Mode::Search;
                self.focus = true;
            }
            Mode::Idle if keyboard::bound(event, &keys.sort) => self.mode = Mode::Sort,
            Mode::Search if pressed(Key::Escape) => self.close_search(),
            Mode::Sort if pressed(Key::Escape) => self.mode = Mode::Idle,
            Mode::Sort => return keyboard::typed(event).map_or(Out::None, Out::Sort),
            _ => {}
        }
        Out::None
    }

    /// Closes the search and shows everything again from the top.
    pub fn close_search(&mut self) {
        self.query.clear();
        self.mode = Mode::Idle;
        self.selected = 0;
        self.top = true;
    }

    /// A sort letter was used: the list closes and the highlight starts from the top.
    pub fn done_sorting(&mut self) {
        self.mode = Mode::Idle;
        self.selected = 0;
        self.top = true;
    }

    /// The search field or the sort guide, whichever is open, above the list. Returns the letter of the sort entry that
    /// was clicked, so a click does what its key does.
    pub fn controls(&mut self, ui: &mut Ui, salt: &str, sorts: &[Entry]) -> Option<char> {
        match self.mode {
            Mode::Idle => None,
            Mode::Search => {
                let id = Id::unique(("search", salt));
                if field(ui, Input::search(&mut self.query), id, &mut self.focus).changed() {
                    self.selected = 0;
                    self.top = true;
                }
                ui.add_space(4.0);
                None
            }
            Mode::Sort => {
                let chosen = guide(ui, sorts);
                ui.add_space(4.0);
                chosen.and_then(|n| sorts[n].0.chars().next())
            }
        }
    }

    /// There is a search text to filter by.
    pub fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The indices of the items the search matches, best first; `None` while there is nothing to search for.
    pub fn matches<S: AsRef<str>>(&self, items: impl Iterator<Item = S>) -> Option<Vec<usize>> {
        self.searching().then(|| library::fuzzy(items, &self.query))
    }

    /// The item to mark: the highlighted one, if the page shows its highlight (`focused`) and is not being sorted.
    pub fn highlighted(&self, focused: bool) -> Option<usize> {
        (focused && self.mode != Mode::Sort).then_some(self.selected)
    }

    /// Applies the moves that came in since the last frame to a list of `len` items in rows of `cols`.
    /// Returns whether the highlight must be scrolled into view.
    fn step(&mut self, len: usize, cols: usize) -> bool {
        let steps = std::mem::take(&mut self.steps);
        let moved = steps != (0, 0) && len > 0;
        if moved {
            let step = steps.0 as i64 + steps.1 as i64 * cols as i64;
            self.selected = (self.selected as i64 + step).clamp(0, len as i64 - 1) as usize;
        }
        self.selected = self.selected.min(len.saturating_sub(1));
        moved || std::mem::take(&mut self.reveal) || self.top
    }

    /// The keyboard's asks of a list of `len` items in rows of `cols` for this frame: the highlight after the moves,
    /// whether Enter was pressed, and where to scroll.
    pub fn frame(&mut self, len: usize, cols: usize) -> Frame {
        let reveal = self.step(len, cols);
        Frame {
            selected: self.selected,
            enter: std::mem::take(&mut self.enter),
            top: std::mem::take(&mut self.top),
            reveal,
        }
    }

    /// The highlighted item was acted on (played, or its options opened): a search closes. Returns whether it did.
    pub fn close_if_searching(&mut self) -> bool {
        let searching = self.mode == Mode::Search;
        if searching {
            self.close_search();
        }
        searching
    }
}

/// What the keyboard asks of a list this frame (see `Prompt::frame`).
pub struct Frame {
    /// The highlighted item, after this frame's moves.
    pub selected: usize,
    /// Play it.
    pub enter: bool,
    /// Scroll back to the first item.
    top: bool,
    /// Scroll the highlighted item into view.
    reveal: bool,
}

impl Frame {
    /// The list, scrolled where the keyboard asks: to the top after a new search, to the highlight after a move.
    pub fn scroll<'a>(&self, list: VirtualList<'a>) -> VirtualList<'a> {
        if self.top {
            list.scroll_to(0, Some(Align::Min))
        } else if self.reveal {
            list.scroll_to(self.selected, None)
        } else {
            list
        }
    }
}
