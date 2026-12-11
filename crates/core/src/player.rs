//! The app's own words for what a player has and does: tracks, the status and the commands. The UI knows only
//! these; what talks to a real player (`backend`) translates to and from them.

use std::time::Duration;

/// A song, in the queue or in the library.
#[derive(Clone, Default)]
pub struct Track {
    /// The backend's id of this entry in the queue (0 outside the queue).
    pub id: u32,
    /// The path of the file in the library.
    pub file: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    /// Every other tag, as (name, value).
    pub tags: Vec<(String, String)>,
    pub duration: Option<Duration>,
    /// When the file last changed (ISO 8601), or "".
    pub modified: String,
}

impl Track {
    /// The title tag, else the file's name.
    pub fn name(&self) -> &str {
        self.title.as_deref().unwrap_or_else(|| self.file.rsplit('/').next().unwrap_or(&self.file))
    }

    /// The value of a tag, ignoring the case of its name.
    pub fn tag(&self, name: &str) -> Option<&str> {
        self.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// What a search matches the song against: "title artist album", lowercase.
    pub fn haystack(&self) -> String {
        let (artist, album) = (self.artist.as_deref().unwrap_or(""), self.tag("Album").unwrap_or(""));
        format!("{} {artist} {album}", self.title.as_deref().unwrap_or(&self.file)).to_lowercase()
    }

    /// The folder the file is in ("" at the library's root).
    pub fn dir(&self) -> &str {
        self.file.rsplit_once('/').map_or("", |(dir, _)| dir)
    }
}

/// Whether something is playing.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Playback {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// What the player is doing.
#[derive(Clone, Default, PartialEq)]
pub struct Status {
    pub playback: Playback,
    /// The queue position of the current song.
    pub song: Option<usize>,
    pub elapsed: Duration,
    pub duration: Duration,
    /// Changes whenever the queue does.
    pub queue_version: u32,
}

/// A request to the player. They are carried out in the order they were sent.
#[derive(Debug)]
pub enum Cmd {
    /// Replace the queue with these files and play it.
    PlayAlbum(Vec<String>),
    /// Play the song at this queue position.
    PlayPos(u32),
    /// Play, or resume.
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Prev,
    /// Move to this many seconds into the current song.
    Seek(f64),
    /// Add songs to the end of the queue.
    Queue(Vec<String>),
    /// Add songs to a stored playlist (made if it does not exist).
    Playlist(String, Vec<String>),
    /// Put the queue in this order, given as song ids; the song that is playing keeps playing.
    Order(Vec<u32>),
    /// Nothing to do: only wakes the worker, which then looks at the media keys.
    Wake,
}

/// A time or a length: `3:07`, or `1:12:30` from an hour on.
pub fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (hours, minutes, seconds) = (s / 3600, s / 60 % 60, s % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::fmt_time;

    #[test]
    fn hours_show_from_an_hour_on() {
        assert_eq!((fmt_time(187.9), fmt_time(3599.0)), ("3:07".into(), "59:59".into()));
        assert_eq!((fmt_time(3600.0), fmt_time(4350.0)), ("1:00:00".into(), "1:12:30".into()));
    }
}
