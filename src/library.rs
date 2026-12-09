//! Albums: one per directory in the MPD database, with sorting and searching.

use crate::covers::Cover;
use mpd::{Client, Song};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Album {
    pub dir: String,
    pub name: String,
    pub artist: String,
    pub year: String,
    /// Last-modified timestamp of the first track (ISO 8601, sorts lexically).
    pub added: String,
    pub files: Vec<String>,
    pub cover: Cover,
    search: String,
}

impl Album {
    /// True if every term occurs in "artist album year".
    pub fn matches(&self, terms: &[String]) -> bool {
        terms.iter().all(|t| self.search.contains(t.as_str()))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Artist,
    Album,
    Year,
    Added,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Artist, Sort::Album, Sort::Year, Sort::Added];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Artist => "Artist",
            Sort::Album => "Album",
            Sort::Year => "Year",
            Sort::Added => "Recently added",
        }
    }

    pub fn apply(self, v: &mut [&Album]) {
        match self {
            Sort::Artist => v.sort_by_cached_key(|a| (a.artist.to_lowercase(), a.year.clone(), a.name.to_lowercase())),
            Sort::Album => v.sort_by_cached_key(|a| a.name.to_lowercase()),
            Sort::Year => v.sort_by_cached_key(|a| (a.year.clone(), a.artist.to_lowercase(), a.name.to_lowercase())),
            Sort::Added => v.sort_by(|a, b| b.added.cmp(&a.added)),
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
        let first = c.lsinfo(at(&files[0]))?.into_iter().next().unwrap_or_default();
        albums.push(album(dir, files, &first, music_dir));
    }
    Ok(albums)
}

/// The mpd crate only accepts a `Song` as a path argument.
pub fn at(file: &str) -> Song {
    Song { file: file.to_string(), ..Default::default() }
}

fn tag<'a>(s: &'a Song, key: &str) -> Option<&'a str> {
    s.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
}

fn album(dir: String, files: Vec<String>, first: &Song, music_dir: &Path) -> Album {
    let fallback = dir.rsplit('/').next().unwrap_or("").to_string();
    let name = tag(first, "Album").map(str::to_string).unwrap_or(fallback);
    let artist = tag(first, "AlbumArtist").or(first.artist.as_deref()).unwrap_or("").to_string();
    let year: String = tag(first, "Date").unwrap_or("").chars().take(4).collect();
    let search = format!("{artist} {name} {year}").to_lowercase();
    Album {
        cover: Cover { file: find_cover(&music_dir.join(&dir)), track: files[0].clone(), stamp: first.last_mod.clone().unwrap_or_default() },
        added: first.last_mod.clone().unwrap_or_default(),
        dir, name, artist, year, files, search,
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
