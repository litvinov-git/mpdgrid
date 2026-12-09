mod app;
mod backend;
mod cli;
mod config;
mod covers;
mod layout;
mod library;
mod pages;
mod playbar;
mod state;
mod theme;

fn main() -> eframe::Result {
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
    // On Wayland the Vulkan path can leave the window showing its first frame until the pointer moves;
    // OpenGL does not. Still overridable from the environment.
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // Safety: nothing else is running yet, so nothing else can read the environment.
        unsafe { std::env::set_var("WGPU_BACKEND", "gl") };
    }
    let cfg = config::Config::load(config).unwrap_or_else(|e| {
        eprintln!("config error: {e}");
        std::process::exit(1)
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("mpdgrid").with_inner_size([1100.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "mpdgrid",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            let saved = state::load();
            // Configured scale wins; otherwise the last one used (and keep remembering it).
            let scale = cfg.ui_scale.or(saved.ui_scale).unwrap_or(1.0).clamp(0.5, 4.0);
            cc.egui_ctx.set_zoom_factor(scale);
            let app = app::App::new(backend::Backend::spawn(cfg.clone(), cc.egui_ctx.clone()), &cfg, saved, scale);
            Ok(Box::new(app))
        }),
    )
}
