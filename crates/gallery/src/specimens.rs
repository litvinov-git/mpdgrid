//! The widgets of `deskkit` on fake data, each in the states that tend to break a layout: short, long, empty. Add a
//! specimen here and it shows up in the window (`gallery`) and in the screenshots (`gallery --shot NAME`).

use deskkit::widgets::{Entry, entry, field, guide, list, row, rows, soft};
use egui::Ui;
use fastframe_ui::Input;

/// A named piece to look at.
pub struct Specimen {
    /// What the sidebar and `--shot` call it.
    pub name: &'static str,
    /// Draws it; `state` is the gallery's fake state (a search text, a choice) and survives between frames.
    pub show: fn(&mut Ui, &mut State),
}

/// What the specimens need to be interactive.
#[derive(Default)]
pub struct State {
    /// The text of the search field.
    pub query: String,
    /// The entry of the sort guide that was clicked.
    pub sort: usize,
    /// The field takes the keyboard on its first frame.
    pub focus: bool,
}

/// Every specimen, in the sidebar's order.
pub const ALL: &[Specimen] = &[
    Specimen { name: "sort guide", show: sort_guide },
    Specimen { name: "options guide", show: options_guide },
    Specimen { name: "guide, many entries", show: many_entries },
    Specimen { name: "details list", show: details },
    Specimen { name: "keybinds list", show: keybinds },
    Specimen { name: "queue rows", show: queue },
    Specimen { name: "search field", show: search },
];

/// Looks a specimen up by name (case-insensitive, `-` or `_` for a space).
pub fn find(name: &str) -> Option<&'static Specimen> {
    let norm = |s: &str| s.to_lowercase().replace(['-', '_'], " ");
    ALL.iter().find(|s| norm(s.name) == norm(name))
}

/// The body text size of the current style.
fn body(ui: &Ui) -> f32 {
    egui::TextStyle::Body.resolve(ui.style()).size
}

/// The sort choice of the albums page.
fn sort_guide(ui: &mut Ui, st: &mut State) {
    let names = ["artist", "title", "year", "new", "random", "invert"];
    let entries: Vec<Entry> = names.iter().enumerate().map(|(i, n)| entry(&n[..1], n, i == st.sort)).collect();
    if let Some(i) = guide(ui, &entries, true) {
        st.sort = i;
    }
}

/// The options of a highlighted item, with stored playlists picked by digit.
fn options_guide(ui: &mut Ui, _: &mut State) {
    let mut entries =
        vec![entry("a", "add to playlist", false), entry("q", "queue", false), entry("n", "new playlist", false)];
    entries.extend(
        ["Night drives", "Jazz", "Concentration"]
            .iter()
            .enumerate()
            .map(|(i, p)| (format!("{}", i + 1), p.to_string(), false)),
    );
    guide(ui, &entries, false);
}

/// Enough entries to wrap onto several lines in a narrow pane.
fn many_entries(ui: &mut Ui, _: &mut State) {
    let names =
        ["artist", "title", "year", "new", "random", "invert", "length", "played", "added", "genre", "composer"];
    let entries: Vec<Entry> = names.iter().map(|n| entry(&n[..1], n, false)).collect();
    guide(ui, &entries, true);
}

/// The item's details: a name and its value, one very long.
fn details(ui: &mut Ui, _: &mut State) {
    let pairs = pairs(&[
        ("title", "Teardrop"),
        ("artist", "Massive Attack"),
        ("album", "Mezzanine"),
        ("year", "1998"),
        ("length", "5:29"),
        ("path", "Massive Attack/Mezzanine (1998) [FLAC 24-96 remaster, deluxe edition]/01 - Angel.flac"),
        ("comment", ""),
    ]);
    list(ui, &pairs, body(ui), false);
}

/// The keybinds pane: an action and its key at the right.
fn keybinds(ui: &mut Ui, _: &mut State) {
    let pairs =
        pairs(&[("Search", "f"), ("Sort", "s"), ("Options", ";"), ("Switch the view", "v"), ("Zoom in", "Ctrl +")]);
    list(ui, &pairs, body(ui), true);
}

/// Queue rows: the playing one, a long title, a highlighted one.
fn queue(ui: &mut Ui, _: &mut State) {
    let size = body(ui);
    let songs = [
        "Angel",
        "Risingson",
        "Teardrop",
        "Inertia Creeps",
        "Exchange",
        "Dissolved Girl",
        "Man Next Door",
        "Black Milk",
    ];
    rows(ui, songs.len(), size).show(ui, |ui, i| {
        let fill = (i == 2).then(|| ui.visuals().widgets.active.bg_fill);
        let color = if i == 2 { ui.visuals().text_color() } else { soft(ui) };
        row(ui, size, (&format!("{}", i + 1), size * 2.0), (songs[i], color), size * 3.5, fill);
    });
}

/// The boxless search field.
fn search(ui: &mut Ui, st: &mut State) {
    let first = !std::mem::replace(&mut st.focus, true);
    let mut focus = first;
    field(ui, Input::search(&mut st.query).clear_on_escape(false), egui::Id::unique("gallery-search"), &mut focus);
}

/// Owned pairs from literals.
fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}
