//! The options pane: it takes the place of Now playing and shows the cover and the details of the album or song the
//! options are for, with the options (add to a playlist, queue, new playlist) below.

use super::prompt::{Action, Options, Target, show_options};
use super::{draw_cover, fmt_time};
use crate::{covers::{Cover, Covers}, library::Album};
use egui::{RichText, Ui, vec2};
use fastframe_ui::{DescriptionList, Size};
use mpd::Song;
use std::path::Path;

/// What the pane says about the item: its cover, a title and a subtitle, and labelled details.
struct Item {
    cover: Cover,
    title: String,
    subtitle: String,
    details: Vec<(&'static str, String)>,
}

fn tag<'a>(song: &'a Song, key: &str) -> Option<&'a str> {
    song.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
}

/// The details of `target`, from the library and the queue.
fn item(target: &Target, albums: &[Album], queue: &[Song]) -> Item {
    match target {
        Target::Album(dir) => match albums.iter().find(|a| &a.dir == dir) {
            Some(a) => Item {
                cover: a.cover.clone(),
                title: a.name.clone(),
                subtitle: a.artist.clone(),
                details: vec![
                    ("Year", a.year.clone()),
                    ("Songs", a.files.len().to_string()),
                    ("Added", a.added.chars().take(10).collect()),
                    ("Folder", a.dir.clone()),
                ],
            },
            None => Item { cover: Cover { file: None, track: String::new(), stamp: String::new() }, title: dir.clone(), subtitle: String::new(), details: vec![] },
        },
        Target::Song(file) => {
            let song = queue.iter().find(|s| &s.file == file);
            let dir = Path::new(file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let cover = albums.iter().find(|a| a.dir == dir).map(|a| a.cover.clone()).unwrap_or(Cover {
                file: None,
                track: file.clone(),
                stamp: song.and_then(|s| s.last_mod.clone()).unwrap_or_default(),
            });
            let title = song.and_then(|s| s.title.clone()).unwrap_or_else(|| file.rsplit('/').next().unwrap_or(file).to_string());
            let mut details = vec![];
            if let Some(s) = song {
                let number = match (tag(s, "Track"), tag(s, "Disc")) {
                    (Some(t), Some(d)) => format!("{t} (disc {d})"),
                    (Some(t), None) => t.to_string(),
                    _ => String::new(),
                };
                details = vec![
                    ("Album", tag(s, "Album").unwrap_or("").to_string()),
                    ("Track", number),
                    ("Year", tag(s, "Date").unwrap_or("").chars().take(4).collect()),
                    ("Genre", tag(s, "Genre").unwrap_or("").to_string()),
                    ("Length", s.duration.map_or(String::new(), |d| fmt_time(d.as_secs_f64()))),
                ];
            }
            details.push(("File", file.clone()));
            Item { cover, title, subtitle: song.and_then(|s| s.artist.clone()).unwrap_or_default(), details }
        }
    }
}

/// Draws the pane over the whole `ui`. Returns what a click on an option chose.
pub fn show(ui: &mut Ui, options: &mut Options, playlists: &[String], albums: &[Album], queue: &[Song], covers: &mut Covers) -> Option<Action> {
    let item = item(&options.target, albums, queue);
    let avail = ui.available_size();
    let mut chosen = None;
    if avail.x > avail.y {
        let side = avail.y.min(avail.x * 0.5);
        ui.horizontal_top(|ui| {
            draw_cover(ui, &item.cover, side, covers);
            ui.add_space(6.0);
            ui.allocate_ui(vec2(ui.available_width(), avail.y), |ui| ui.vertical(|ui| chosen = details(ui, &item, options, playlists)));
        });
    } else {
        let side = avail.x.min(avail.y * 0.45);
        ui.vertical_centered(|ui| draw_cover(ui, &item.cover, side, covers));
        chosen = details(ui, &item, options, playlists);
    }
    chosen
}

/// The title, the details and the options, in a column.
fn details(ui: &mut Ui, item: &Item, options: &mut Options, playlists: &[String]) -> Option<Action> {
    // A little larger than the body text, like Now playing's.
    let size = egui::TextStyle::Body.resolve(ui.style()).size * 1.25;
    ui.add_space(size * 0.5);
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(RichText::new(&item.title).size(size * 1.2).strong()).truncate());
        ui.add(egui::Label::new(RichText::new(&item.subtitle).size(size * 0.85).weak()).truncate());
    });
    ui.add_space(size * 0.8);
    let mut list = DescriptionList::new().size(Size::Large).label_width(size * 6.0);
    for (label, value) in item.details.iter().filter(|(_, v)| !v.is_empty()) {
        list = list.item(*label, value.as_str(), 1);
    }
    ui.add(list);
    ui.add_space(size);
    // The options sit right below the details, in room for a few rows.
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size * 6.0), egui::Sense::hover());
    show_options(ui, rect, options, playlists)
}
