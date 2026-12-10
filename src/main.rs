//! mpdgrid: an album-focused MPD frontend (Qt Quick, through Qt Bridge). See `CLAUDE.md` and `docs/`.

mod app;
mod backend;
mod cli;
mod config;
mod covers;
mod details;
mod library;
mod state;

use qtbridge::QApp;

/// Reads the command line and the config, then opens the window.
fn main() {
    let config = match cli::parse(std::env::args_os().skip(1)) {
        Ok(cli::Cli::Run { config }) => config,
        Ok(cli::Cli::Help) => return print!("mpdgrid {}\n{}", env!("CARGO_PKG_VERSION"), cli::USAGE),
        Ok(cli::Cli::Version) => return println!("mpdgrid {}", env!("CARGO_PKG_VERSION")),
        Err(e) => {
            eprintln!("mpdgrid: {e}\nTry 'mpdgrid --help'.");
            std::process::exit(2)
        }
    };
    let cfg = config::Config::load(config).unwrap_or_else(|e| {
        eprintln!("config error: {e}");
        std::process::exit(1)
    });
    // The application must exist before any QObject does.
    let mut qt = QApp::new();
    let player = app::Player::start(cfg);
    let code = qt.application_name("mpdgrid").set_initial_object("backend", player).load_qml(app::QML).run();
    std::process::exit(code)
}
