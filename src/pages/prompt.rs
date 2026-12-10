//! What the album grid and the queue have in common: the search field and the sort list, drawn in place above the
//! items and driven by single keys.

use super::options::Target;
use super::tiles::{Tile, tile_height, tiles_in};
use crate::{config::Keys, view::Nav};
use egui::{Align, Event, Id, Key, Sense, Ui, vec2};
use fastframe_ui::{Input, VirtualList, input_styles};

/// Which prompt is open above the list.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Idle,
    Search,
    Sort,
}

/// What an event did that its page has to carry out.
pub enum Out {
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
    steps: (i32, i32),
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

    /// Asks for the options of the highlighted item (or, with nothing highlighted, the playing one).
    pub fn ask_options(&mut self) {
        self.want_options = true;
    }

    /// Answers an options request: the highlighted item's when the page has the keyboard, else the playing one's.
    pub fn answer_options(
        &mut self,
        focused: bool,
        highlighted: impl FnOnce() -> Option<Target>,
        playing: impl FnOnce() -> Option<Target>,
    ) {
        if std::mem::take(&mut self.want_options) {
            self.target = if focused { highlighted() } else { playing() };
        }
    }

    /// The item the options were asked for, once its page has found it.
    pub fn take_target(&mut self) -> Option<Target> {
        self.target.take()
    }

    /// The keys that open and close the prompts. Sort letters go back to the page.
    pub fn handle(&mut self, event: &Event, keys: &Keys) -> Out {
        let pressed = |k: Key| matches!(event, Event::Key { key, pressed: true, .. } if *key == k);
        match (self.mode, event) {
            (Mode::Idle, Event::Text(t)) if *t == keys.search => {
                self.mode = Mode::Search;
                self.focus = true;
            }
            (Mode::Idle, Event::Text(t)) if *t == keys.sort => {
                self.mode = Mode::Sort;
                self.focus = true;
            }
            (Mode::Search, _) if pressed(Key::Escape) => self.close_search(),
            (Mode::Sort, Event::Text(t)) if t.chars().count() == 1 => {
                return Out::Sort(t.chars().next().unwrap().to_ascii_lowercase());
            }
            (Mode::Sort, _) if pressed(Key::Escape) => self.mode = Mode::Idle,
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

    /// The search field, above the list, while searching.
    pub fn field(&mut self, ui: &mut Ui, placeholder: &str, salt: &str) {
        if self.mode != Mode::Search {
            return;
        }
        let id = Id::unique(("search", salt));
        let typed = Input::search(&mut self.query)
            .id(id)
            .style(&input_styles::Inline)
            .placeholder(placeholder)
            .width(ui.available_width())
            .show(ui);
        if typed.response.changed() {
            self.selected = 0;
            self.top = true;
        }
        if std::mem::take(&mut self.focus) {
            Input::focus(ui.ctx(), id);
        }
        ui.add_space(4.0);
    }

    /// The "Sort by:" line and the tiles, while sorting. Returns the tile that was clicked.
    pub fn sort_list(&mut self, ui: &mut Ui, salt: &str, tiles: &[Tile]) -> Option<usize> {
        if self.mode != Mode::Sort {
            return None;
        }
        let id = Id::unique(("sort", salt));
        let mut line = String::from("Sort by:");
        Input::new(&mut line).id(id).readonly(true).style(&input_styles::Inline).width(ui.available_width()).show(ui);
        if std::mem::take(&mut self.focus) {
            Input::focus(ui.ctx(), id);
        }
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, tile_height(width, tiles.len())), Sense::hover());
        let chosen = tiles_in(ui, rect, tiles, true);
        ui.add_space(4.0);
        chosen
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

    /// Enter played the highlighted item: a search closes (and the page stops drawing this frame). Returns whether it did.
    pub fn close_after_play(&mut self) -> bool {
        let searching = self.mode == Mode::Search;
        if searching {
            self.close_search();
        }
        searching
    }
}

/// What the keyboard asks of a list this frame (see `Prompt::frame`).
pub struct Frame {
    pub selected: usize,
    pub enter: bool,
    top: bool,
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
