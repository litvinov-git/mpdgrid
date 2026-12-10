# `src/main.rs`

The entry point. It reads the command line and the config, then opens the window.

## What it does
1. `cli::parse` the arguments. `--help` and `--version` print and exit; an unknown flag or extra argument prints
   `mpdgrid: <error>` and `Try 'mpdgrid --help'.` and exits with status 2.
2. `config::Config::load` (a path given on the command line must exist; the default file is created on first run).
   A bad config prints `config error: ...` and exits with status 1.
3. Selects the Slint backend and sets the app id (`mpdgrid`, which the window system sees), creates `ui::MainWindow`,
   then `app::App::start` (state, callbacks, worker threads) and runs the event loop.

## Notes
- The module list at the top is the whole program: `app`, `backend`, `cli`, `config`, `covers`, `details`, `library`,
  `state`, `ui`.
