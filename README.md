# mpdgrid
A dead simple (~1100 lines) and gravely fast (~100 ms to a window once the cover cache is warm) music player for people who listen in albums.

![mpdgrid showing the album grid next to the now playing page](screenshot.png)

## Why?
Almost no music players that I found were simple enough and focused on albums. Many of them also don't look quite right. Or some that check all the boxes are GTK, meaning they take some time to launch, which I, strangely, don't like.
## How?
Technically, this is an mpd frontend (so not an actual player) built on rust, egui and fastframe. It has a simple config and caches the album covers to launch instantly. I chose the stack (based on my experience with other apps built on it, not on hype), and made Claude write it in a couple of hours. I didn't write the full spec at once, so it was built over multiple prompts under active supervision. It's a tool I wanted for my own use, shared in case it is useful to someone else.
## What next?
I am going to add some more features and then maintain it. The main focus now is more keybinds, then the Android app probably. Feature requests and PRs are welcome. You can implement a feature with your own agent, or make it open an issue in this repo. Handcoding would also be welcome, and I hope we will have time for more of it.
## Usage
You need a running MPD with your music in its database, and a recent Rust toolchain (FastFrame needs Rust 1.98+).

```
cargo run --release
```

On the first run a config is created at `~/.config/mpdgrid/config.toml`. Set `music_dir` to the same directory as `music_directory` in your `mpd.conf`. The window shows Now playing and the albums side by side (`v` switches to one page at a time), and Tab moves the focus between them (clicking the bar at the bottom does too). `I` `J` `K` `L` move like the arrow keys, Enter plays the highlighted album or song, and `Space` plays and pauses. Esc closes whatever is open and then unfocuses; moving the pointer into the other pane moves the focus to it. `f` opens a search field that fuzzy-filters the focused page, the albums or the songs of the queue (Enter plays the best match, or the one you moved to), `s` opens its sort options (a letter each: albums by artist, title, year, new or randomly, and a flip; the queue by number, randomly or flipped), `;` opens the options in place of Now playing: the cover and details of the highlighted album or song (or of the one that is playing, when nothing is highlighted), and `A` adds it to a stored playlist, `Q` queues it, `N` starts a new playlist with it, and `?` lists all the keybinds. They can be changed in the `[keys]` section of the config.
