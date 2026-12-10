//! mpdgrid: an album-focused MPD frontend (Slint). See `CLAUDE.md` and `docs/`.

mod app;
mod backend;
mod cli;
mod config;
mod covers;
mod details;
mod library;
mod state;
mod ui;

/// Reads the command line and the config, then opens the window.
fn main() -> Result<(), slint::PlatformError> {
    let config = match cli::parse(std::env::args_os().skip(1)) {
        Ok(cli::Cli::Run { config }) => config,
        Ok(cli::Cli::Help) => {
            print!("mpdgrid {}\n{}", env!("CARGO_PKG_VERSION"), cli::USAGE);
            return Ok(());
        }
        Ok(cli::Cli::Version) => {
            println!("mpdgrid {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Err(e) => {
            eprintln!("mpdgrid: {e}\nTry 'mpdgrid --help'.");
            std::process::exit(2)
        }
    };
    let cfg = config::Config::load(config).unwrap_or_else(|e| {
        eprintln!("config error: {e}");
        std::process::exit(1)
    });
    slint::BackendSelector::new().select()?;
    slint::set_xdg_app_id("mpdgrid")?;
    let window = ui::MainWindow::new()?;
    app::App::start(&window, cfg);
    slint::ComponentHandle::run(&window)
}
