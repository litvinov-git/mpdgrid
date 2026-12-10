//! What the options pane says about an album or a song: a title, a subtitle and labelled details.

use crate::library::Album;
use mpd::Song;

/// Minutes and seconds, as `3:07`.
pub fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The title tag, or the file name without one.
pub fn title(s: &Song) -> String {
    s.title.clone().unwrap_or_else(|| s.file.rsplit('/').next().unwrap_or(&s.file).to_string())
}

/// A capital first letter.
fn capitalized(label: &str) -> String {
    let mut label = label.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    label
}

/// A tag's name as shown: `AlbumArtist` is "Album artist", `MUSICBRAINZ_ALBUMID` is "Musicbrainz albumid".
fn label(key: &str) -> String {
    match key.to_lowercase().as_str() {
        "albumartist" => "Album artist".into(),
        "originaldate" => "Original date".into(),
        "format" => "Audio format".into(),
        "realuri" => "Full path".into(),
        other => capitalized(&other.replace('_', " ")),
    }
}

/// Turns tags into rows: nicer names, dates without the empty time, and a tag with several values (several composers,
/// say) as one row. `skip` names the tags that are shown elsewhere (or are MPD's own bookkeeping).
fn rows<'a>(tags: impl Iterator<Item = &'a (String, String)>, skip: &[&str]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = vec![];
    for (key, value) in tags.filter(|(k, _)| !skip.iter().any(|s| s.eq_ignore_ascii_case(k))) {
        let value = value.trim_end_matches(" 00:00:00");
        let value =
            if key.eq_ignore_ascii_case("added") { value.chars().take(10).collect() } else { value.to_string() };
        match rows.iter_mut().find(|(name, _)| *name == label(key)) {
            Some((_, joined)) => *joined = format!("{joined}, {value}"),
            None => rows.push((label(key), value)),
        }
    }
    rows
}

/// A length in seconds: `3:07`, or `1:12:30` from an hour on.
fn length(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { fmt_time(secs) }
}

/// What is said about an item: the heading and labelled details.
pub struct Item {
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<(String, String)>,
}

/// The details of the album folder or the song file at `path`.
pub fn item(path: &str, albums: &[Album], queue: &[Song]) -> Item {
    let mut details: Vec<(String, String)> = vec![];
    let (heading, subtitle);
    if let Some(a) = albums.iter().find(|a| a.dir == path) {
        details.push(("Artist".to_string(), a.artist.clone()));
        // MPD's own fields (the length of one song, when it was added) are not about the album.
        details.extend(rows(a.tags.iter(), &["Duration", "Added"]));
        details.extend([
            ("Songs".to_string(), a.files.len().to_string()),
            ("Length".to_string(), length(a.length)),
            ("Added".to_string(), a.added.chars().take(10).collect()),
            ("Path".to_string(), a.dir.clone()),
        ]);
        (heading, subtitle) = (a.name.clone(), a.artist.clone());
    } else {
        let song = queue.iter().enumerate().find(|(_, s)| s.file == path);
        if let Some((position, s)) = song {
            // Every tag the file has (the title and the artist are the heading), then what MPD knows about it.
            details.extend(rows(s.tags.iter(), &["Title", "Duration", "Time"]));
            details.push(("Length".to_string(), s.duration.map_or(String::new(), |d| length(d.as_secs_f64()))));
            details.push(("Modified".to_string(), s.last_mod.as_deref().unwrap_or("").chars().take(10).collect()));
            details.push(("In the queue".to_string(), format!("{} of {}", position + 1, queue.len())));
        }
        details.push(("Path".to_string(), path.to_string()));
        heading = song.map_or_else(|| path.rsplit('/').next().unwrap_or(path).to_string(), |(_, s)| title(s));
        subtitle = song.and_then(|(_, s)| s.artist.clone()).unwrap_or_default();
    }
    details.retain(|(_, value)| !value.is_empty());
    Item { title: heading, subtitle, rows: details }
}
