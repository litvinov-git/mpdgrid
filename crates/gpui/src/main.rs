//! mpdgrid with GPUI and gpui-component. The player, the library, the config and the covers loader are `mpdgrid-core`;
//! this crate is the window, its keys and what it draws.

mod app;
mod covers;
mod grid;
mod guide;
mod keys;
mod now_playing;
mod page;
mod panes;
mod playbar;

use gpui::{AppContext as _, WindowOptions};
use gpui_component::{Root, Theme, ThemeMode};
use mpdgrid_core::{backend, cli, state};

fn main() {
    let cfg = cli::config_or_exit();
    let saved = state::load();
    let (wake, woken) = async_channel::unbounded();
    let notify = move || {
        let _ = wake.try_send(());
    };
    gpui_platform::application().with_assets(gpui_kit_assets::AllAssets).run(move |cx| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        keys::bind(cx, &cfg.keys);
        let options = WindowOptions { app_id: Some("mpdgrid".into()), ..Default::default() };
        let opened = cx.open_window(options, move |window, cx| {
            let backend = backend::Backend::spawn(cfg.clone(), notify.clone());
            let covers = covers::Covers::new(backend::art(&cfg), notify);
            let view = cx.new(|cx| app::App::new(backend, covers, cfg, saved, woken, window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        });
        cx.spawn(async move |_| {
            if let Err(e) = opened.await {
                eprintln!("mpdgrid: no window: {e}");
                std::process::exit(1)
            }
        })
        .detach();
        cx.activate(true);
    });
}
