mod app;
mod backend;
mod config;
mod covers;
mod layout;
mod library;
mod pages;
mod playbar;
mod state;
mod theme;

fn main() -> eframe::Result {
    let cfg = config::Config::load().unwrap_or_else(|e| {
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
