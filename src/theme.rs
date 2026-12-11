//! Dark, square-cornered look: one palette for every FastFrame component and egui's own widgets,
//! drawn in the system's own UI font (with installed fonts for scripts it lacks).

use egui::Color32;
use fastframe_ui::{BaseColors, Colors, Look, Shape, Size, Theme};

/// Sets the fonts and the look (colours, square corners) on the egui context. Call it once, before the first frame.
pub fn install(ctx: &egui::Context) {
    // Platform UI font + installed fallbacks (CJK, Arabic, ...), rendered with the desktop's hinting and antialiasing.
    let rendering = fastframe_text::detect();
    let mut fonts = fastframe_fonts::FontSetup::default().definitions();
    rendering.apply_to(&mut fonts);
    ctx.set_fonts(fonts);
    let rgb = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    let base = BaseColors {
        window: rgb(0x0a0a0b),
        panel: rgb(0x111113),
        surface: rgb(0x18181b),
        surface_hover: rgb(0x232327),
        surface_active: rgb(0x2d2d32),
        outline: rgb(0x2a2a2f),
        text: rgb(0xe4e4e7),
        secondary: rgb(0x8b8b94),
        accent: rgb(0xe4e4e7),
        accent_hover: rgb(0xffffff),
        on_accent: rgb(0x0a0a0b),
        ..BaseColors::neutral(true)
    };
    let theme = Theme::uniform("mpdgrid", Colors::from_base("mpdgrid", true, &base));
    let mut shape = Shape { radius: 0.0, radius_lg: 0.0, ..Shape::default() };
    // FastFrame's inputs (the search field, a playlist's name) type in the body size, like the rest of the text.
    shape.controls.text_sizes[Size::Medium] = egui::TextStyle::Body.resolve(&ctx.style_of(egui::Theme::Dark)).size;
    fastframe_ui::set_look(ctx, Look::new("mpdgrid", shape).with_theme(theme).egui_visuals(true));
    ctx.set_theme(egui::Theme::Dark);
    // After the look has set the visuals, for both themes.
    ctx.all_styles_mut(|style| rendering.apply_to_visuals(&mut style.visuals));
}
