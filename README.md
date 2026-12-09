# mpdgrid
A dead simple (~1100 lines) and gravely fast (~150 ms to a window) music player for people who listen in albums. Configurable keybinds soon.

![mpdgrid showing the album grid next to the now playing page](screenshot.png)

## Why?
Almost no music players that I found were simple enough and focused on albums. Many of them also don't look quite right. Or some that check all the boxes are GTK, meaning they take some time to launch, which I, strangely, don't like.
## How?
Technically, this is an mpd frontend (so not an actual player) built on rust, egui and fastframe. It has a simple config and caches the album covers to launch instantly. I chose the stack (based on my experience with other apps built on it, not on hype), and made Claude write it in a couple of hours. I was too lazy to write the full spec at once, so it was multiple prompts and active supervision. It simply is a thing I want to have for my own use, so please, if you happen to use it, do not respect my effort as not much was there.  
## What next?
I am going to add some more features and then maintain it. The main focus now is the keybinds, then the Android app probably. If you need a feature, feel free to make your agent implement it. Or make your agent write an issue in this repo so my agent implements the feature, if you prefer my supervision over yours. 
