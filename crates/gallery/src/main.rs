//! gallery: the desktop's widgets on fake data, to draft and style them without building an app.
//!
//! ```text
//! gallery                                  the window: pick a specimen, tweak the theme, see it at three widths
//! gallery --list                           the specimens' names
//! gallery --shot NAME OUT.png [--scale S] [--size WxH] [--theme FILE]
//!                                          one specimen as a PNG, headless (OUT is an absolute path)
//! ```

mod shot;
mod specimens;
mod tweak;

use deskkit::theme::Theme;
use specimens::State;
use std::path::PathBuf;

/// The widths of the matrix's columns, in points: a narrow side panel, a normal one, a full page.
const WIDTHS: [f32; 3] = [320.0, 560.0, 900.0];

/// The window's state.
struct Gallery {
    /// The specimen shown.
    selected: usize,
    /// Fake state the specimens share.
    state: State,
    /// The tweak panel.
    tweak: tweak::Tweak,
    /// Whether the tweak panel is open.
    tweaking: bool,
    /// Whether the specimen is shown at three widths side by side.
    matrix: bool,
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("specimens").resizable(false).show(ui, |ui| {
            for (i, s) in specimens::ALL.iter().enumerate() {
                ui.selectable_value(&mut self.selected, i, s.name);
            }
            ui.add_space(12.0);
            ui.checkbox(&mut self.matrix, "three widths");
            ui.checkbox(&mut self.tweaking, "tweak theme");
        });
        if self.tweaking {
            egui::Panel::right("tweak").show(ui, |ui| self.tweak.show(ui));
        }
        let specimen = &specimens::ALL[self.selected];
        egui::CentralPanel::default().show(ui, |ui| {
            if !self.matrix {
                (specimen.show)(ui, &mut self.state);
                return;
            }
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for width in WIDTHS {
                        ui.allocate_ui(egui::vec2(width, ui.available_height()), |ui| {
                            ui.set_width(width);
                            ui.weak(format!("{width} pt"));
                            (specimen.show)(ui, &mut self.state);
                        });
                        ui.separator();
                    }
                });
            });
        });
    }
}

/// `--shot NAME OUT.png [--scale S] [--size WxH] [--theme FILE]`; returns the error to print.
fn take_shot(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let name = args.next().ok_or("--shot needs a specimen name")?;
    let out = PathBuf::from(args.next().ok_or("--shot needs an output path")?);
    let (mut scale, mut size, mut theme) = (1.0, (900.0, 500.0), Theme::desk());
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--scale" => scale = value()?.parse().map_err(|_| "bad --scale")?,
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size is WxH")?;
                size = (w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?);
            }
            "--theme" => theme = deskkit::file::load(&PathBuf::from(value()?))?,
            other => return Err(format!("unknown flag `{other}`")),
        }
    }
    shot::render(&name, &out, size, scale, &theme)
}

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--list") => specimens::ALL.iter().for_each(|s| println!("{}", s.name)),
        Some("--shot") => {
            if let Err(e) = take_shot(args) {
                eprintln!("gallery: {e}");
                std::process::exit(1);
            }
        }
        Some(other) => {
            eprintln!("gallery: unknown argument `{other}`");
            std::process::exit(2);
        }
        None => {
            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default().with_title("gallery").with_inner_size([1200.0, 700.0]),
                ..Default::default()
            };
            return eframe::run_native(
                "gallery",
                options,
                Box::new(|cc| {
                    deskkit::file::install_watched(&cc.egui_ctx);
                    let gallery = Gallery {
                        selected: 0,
                        state: State::default(),
                        tweak: tweak::Tweak::new(),
                        tweaking: false,
                        matrix: false,
                    };
                    Ok(Box::new(gallery))
                }),
            );
        }
    }
    Ok(())
}
