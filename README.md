# mpdgrid
A dead simple (~2,100 lines of code) and gravely fast (~100 ms to a window once the cover cache is warm) music player for people who listen in albums.

![mpdgrid showing the album grid next to the now playing page](screenshot.png)

### Layouts
Split view (above) or one page at a time (`v`); the layout follows the shape and size of the window.

| One page: the album grid | Options for an album (`;`) |
| --- | --- |
| ![The album grid filling the window](screenshots/grid.jpg) | ![An album's actions and details next to the grid](screenshots/options.jpg) |
| **Sorting (`s`)** | **Keybinds (`?`)** |
| ![The sort keys above the album grid](screenshots/sort.jpg) | ![The list of keybinds next to the grid](screenshots/keys.jpg) |

### Window sizes
<p>
  <img src="screenshots/tall.jpg" width="38%" alt="A tall window: Now playing on top, the albums below">
  <img src="screenshots/small.jpg" width="35%" alt="A small window in split view">
  <img src="screenshots/small-single.jpg" width="25%" alt="A small narrow window showing Now playing alone">
</p>

## Why?
Almost no music players that I found were simple enough and focused on albums. Many of them also don't look quite right. Or some that check all the boxes are GTK, meaning they take some time to launch, which I, strangely, don't like.
## How?
Technically, this is an mpd frontend (so not an actual player) built on rust, egui and fastframe. It has a simple config and caches the album covers to launch instantly. I chose the stack (based on my experience with other apps built on it, not on hype), and made Claude write it in a couple of hours. I didn't write the full spec at once, so it was built over multiple prompts under active supervision. It's a tool I wanted for my own use, shared in case it is useful to someone else.
## What next?
I am going to add some more features and then maintain it. The main focus now is more keybinds, then the Android app probably. Feature requests and PRs are welcome. You can implement a feature with your own agent, or make it open an issue in this repo. Handcoding would also be welcome, and I hope we will have time for more of it.
## Some experiments
This app is also used as a testing ground to determine which framework would be best to use for a larger project: egui (`main`), Qt Quick (`qt`) and Slint (`slint`). [BENCHMARKS.md](BENCHMARKS.md)
compares them: startup time, memory, CPU and GPU use, large libraries, how much code each took, and how well each
would take new features.

## Usage
You need a running MPD with your music in its database, and a recent Rust toolchain (FastFrame needs Rust 1.98+).

```
cargo run --release
```

On the first run a config is created at `~/.config/mpdgrid/config.toml`. Set `music_dir` to the same directory as `music_directory` in your `mpd.conf`.

The window shows Now playing and the albums side by side. One of them has the focus (move the pointer over the other, or press `Tab`), and the keys act on it.

### Keys
| Key | What it does |
| --- | --- |
| `Tab` | Move the focus between Now playing and the albums (clicking the bar at the bottom does too). |
| `v` | Switch between the side-by-side view and one page at a time. The choice is remembered. |
| `i` `k` `j` `l`, or the arrows | Move the highlight (up, down, left, right). |
| `Enter` | Play the highlighted album or song. |
| `Space` | Play or pause. |
| `f` | Search the focused page, the albums or the songs of the queue: a field opens and the list is fuzzy-filtered as you type. `Enter` plays the best match (or the one you moved to with the arrows), `Esc` closes it. |
| `s` | Sort the focused page by a single letter. Albums: `A` artist, `T` title, `Y` year, `N` new, `R` random, `F` flips the order. The queue: `N` number (the album's order), `R` random, `F` flip. Sorting the queue reorders MPD's queue; the song that is playing keeps playing. |
| `;` | Options for the highlighted album or song (see below). |
| `?` | List the keybinds. |
| `Esc` | Close what is open, then clear the highlight. |
| `Ctrl` `+` / `-` | Zoom. The scale is remembered unless the config sets `ui_scale`. |

The keys `f`, `s`, `?`, `v`, `;` and `i` `k` `j` `l` can be changed in the `[keys]` section of the config.

### Options
`;` replaces Now playing with a pane showing the cover and the highlighted album or song, or the one that is playing when nothing is highlighted (after `Esc`). The options are on top:
- `A` adds it to a stored playlist (pick one with `1` to `9`),
- `Q` adds it to the end of the queue,
- `N` starts a new stored playlist with it (type the name and press `Enter`).

Under them is a list of what is known about the item: every tag, the length, when it was added, the path. `Esc` goes back a step or closes the pane.
