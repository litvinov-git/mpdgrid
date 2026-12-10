//! Albums: one per directory in the MPD database, with their sort orders and fuzzy search.

use crate::covers::Cover;
use mpd::{Client, Song};
use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// An album: one folder of the MPD library, with what the grid shows about it.
pub struct Album {
    pub dir: String,
    pub name: String,
    pub artist: String,
    pub year: String,
    /// Last-modified timestamp of the first track (ISO 8601, sorts lexically).
    pub added: String,
    pub files: Vec<String>,
    /// The tags of the first song that describe the album (not one track): genre, label, composer and so on.
    pub tags: Vec<(String, String)>,
    /// The length of all the songs together, in seconds.
    pub length: f64,
    pub cover: Cover,
    /// "artist album year", lowercase: what a search matches against.
    search: String,
}

/// The indices of the items matching `query` loosely (its letters in order, as in a fuzzy finder), best match first.
pub fn fuzzy<S: AsRef<str>>(items: impl Iterator<Item = S>, query: &str) -> Vec<usize> {
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, usize)> = items
        .enumerate()
        .filter_map(|(i, item)| {
            pattern.score(Utf32Str::new(item.as_ref(), &mut buf), &mut matcher).map(|score| (score, i))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, i)| i).collect()
}

/// The albums matching `query`, best match first.
pub fn search<'a>(albums: &'a [Album], query: &str) -> Vec<&'a Album> {
    fuzzy(albums.iter().map(|a| a.search.as_str()), query).into_iter().map(|i| &albums[i]).collect()
}

/// The orders the album grid can be sorted in.
#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Artist,
    Title,
    Year,
    Added,
    Random,
}

impl Sort {
    /// Every order, in the order the sort list shows them.
    pub const ALL: [Sort; 5] = [Sort::Artist, Sort::Title, Sort::Year, Sort::Added, Sort::Random];

    /// The name shown in the sort list.
    pub fn label(self) -> &'static str {
        match self {
            Sort::Artist => "artist",
            Sort::Title => "title",
            Sort::Year => "year",
            Sort::Added => "new",
            Sort::Random => "random",
        }
    }

    /// The letter that picks this order in the sort list.
    pub fn key(self) -> char {
        match self {
            Sort::Artist => 'a',
            Sort::Title => 't',
            Sort::Year => 'y',
            Sort::Added => 'n',
            Sort::Random => 'r',
        }
    }

    /// The order a sort letter picks.
    pub fn from_key(c: char) -> Option<Sort> {
        Sort::ALL.into_iter().find(|s| s.key() == c)
    }

    /// Sorts `v`, then reverses it if asked. `seed` picks the shuffle for `Random`.
    pub fn apply(self, v: &mut [&Album], reverse: bool, seed: u64) {
        match self {
            Sort::Artist => v.sort_by_cached_key(|a| (a.artist.to_lowercase(), a.year.clone(), a.name.to_lowercase())),
            Sort::Title => v.sort_by_cached_key(|a| a.name.to_lowercase()),
            Sort::Year => v.sort_by_cached_key(|a| (a.year.clone(), a.artist.to_lowercase(), a.name.to_lowercase())),
            Sort::Added => v.sort_by(|a, b| b.added.cmp(&a.added)),
            Sort::Random => v.sort_by_cached_key(|a| {
                let mut h = DefaultHasher::new();
                (seed, &a.dir).hash(&mut h);
                h.finish()
            }),
        }
        if reverse {
            v.reverse();
        }
    }
}

/// Reads the whole database: group files by directory, read tags from each directory's first file.
pub fn load(c: &mut Client, music_dir: &Path) -> mpd::error::Result<Vec<Album>> {
    let mut dirs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for song in c.listall()? {
        let dir = Path::new(&song.file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        dirs.entry(dir).or_default().push(song.file);
    }
    let mut albums = Vec::with_capacity(dirs.len());
    for (dir, files) in dirs {
        // The folder's own songs, with their lengths; one call per folder, as before.
        let mut songs = c.lsinfo(at(&dir)).unwrap_or_default();
        if songs.is_empty() {
            songs = c.lsinfo(at(&files[0]))?;
        }
        let length = songs.iter().filter_map(|s| s.duration).map(|d| d.as_secs_f64()).sum();
        let first = songs.into_iter().next().unwrap_or_default();
        albums.push(album(dir, files, &first, length, music_dir));
    }
    Ok(albums)
}

/// The mpd crate only accepts a `Song` as a path argument.
pub fn at(file: &str) -> Song {
    Song { file: file.to_string(), ..Default::default() }
}

/// The value of a tag of a song, ignoring the case of the tag name.
fn tag<'a>(s: &'a Song, key: &str) -> Option<&'a str> {
    s.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
}

/// Builds an album from its folder, its files, their total length and the tags of its first file.
fn album(dir: String, files: Vec<String>, first: &Song, length: f64, music_dir: &Path) -> Album {
    let fallback = dir.rsplit('/').next().unwrap_or("").to_string();
    let name = tag(first, "Album").map(str::to_string).unwrap_or(fallback);
    let artist = tag(first, "AlbumArtist").or(first.artist.as_deref()).unwrap_or("").to_string();
    let year: String = tag(first, "Date").unwrap_or("").chars().take(4).collect();
    let search = format!("{artist} {name} {year}").to_lowercase();
    // What is about the album, not about one track (those are shown for songs).
    let per_track = ["Title", "Track", "Disc", "Time", "Name", "Album", "Artist", "AlbumArtist"];
    let tags = first
        .tags
        .iter()
        .filter(|(k, _)| !per_track.iter().any(|t| t.eq_ignore_ascii_case(k)) && !k.to_lowercase().contains("trackid"))
        .cloned()
        .collect();
    Album {
        cover: Cover {
            file: find_cover(&music_dir.join(&dir)),
            track: files[0].clone(),
            stamp: first.last_mod.clone().unwrap_or_default(),
        },
        added: first.last_mod.clone().unwrap_or_default(),
        dir,
        name,
        artist,
        year,
        files,
        tags,
        length,
        search,
    }
}

/// Prefers cover/folder/front/album.{jpg,png}, otherwise any image in the directory.
fn find_cover(dir: &Path) -> Option<PathBuf> {
    let is_image = |p: &PathBuf| {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        matches!(ext.as_str(), "jpg" | "jpeg" | "png")
    };
    let preferred = |p: &PathBuf| {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        !matches!(stem.as_str(), "cover" | "folder" | "front" | "album")
    };
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(is_image).min_by_key(|p| (preferred(p), p.clone()))
}
