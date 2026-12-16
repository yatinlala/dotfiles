//! Drawing primitives and colors.
use anyhow::Result;
use cairo::Context;
use pangocairo::{
    functions::{create_context, show_layout},
    pango::{self, SCALE},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub const HEADER: i32 = 66;
pub const FOOTER: i32 = 52;
// The palette of slop-assistant (FaustoGruv-Dark).
pub const TEXT: u32 = 0xc3bdaa;
pub const DIM: u32 = 0x928374;
pub const ACCENT: u32 = 0x7daea3;
pub const BG: u32 = 0x1d2021;
pub const BORDER: u32 = 0x504945;
pub const SELECTED: u32 = 0x354846;
pub const BRIGHT: u32 = 0xfbf1c7;
pub const GREEN: u32 = 0xa9b665;
pub const RED: u32 = 0xea6962;

pub fn color(c: &Context, color: u32, alpha: f64) {
    let part = |shift: u32| ((color >> shift) & 255) as f64 / 255.;
    c.set_source_rgba(part(16), part(8), part(0), alpha);
}
pub fn rounded(c: &Context, x: i32, y: i32, w: i32, h: i32, r: f64) {
    let (x, y, w, h) = (x as f64 + 0.5, y as f64 + 0.5, w as f64 - 1., h as f64 - 1.);
    c.new_sub_path();
    for (cx, cy, a) in [
        (x + w - r, y + r, -FRAC_PI_2),
        (x + w - r, y + h - r, 0.),
        (x + r, y + h - r, FRAC_PI_2),
        (x + r, y + r, PI),
    ] {
        c.arc(cx, cy, r, a, a + FRAC_PI_2);
    }
    c.close_path();
}
pub fn layout(context: &pango::Context, font: &str, value: &str) -> pango::Layout {
    let layout = pango::Layout::new(context);
    layout.set_font_description(Some(&pango::FontDescription::from_string(&format!("Adwaita Sans {font}"))));
    layout.set_text(value);
    layout
}
/// Draw one line, vertically centered on `y` and shortened to fit `w`. Returns its width.
pub fn text(c: &Context, font: &str, tint: u32, (x, y, w): (i32, i32, i32), value: &str) -> i32 {
    let layout = layout(&create_context(c), font, value);
    layout.set_single_paragraph_mode(true);
    layout.set_width(w * SCALE);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    let (width, height) = layout.pixel_size();
    color(c, tint, 1.);
    c.move_to(x as f64, (y - height / 2) as f64);
    show_layout(c, &layout);
    width
}
pub fn spinner(c: &Context, (x, y): (i32, i32), seconds: f64) -> Result<()> {
    color(c, ACCENT, 1.);
    c.set_line_width(1.8);
    c.new_sub_path();
    c.arc(x as f64, y as f64, 6.5, seconds * 5., seconds * 5. + TAU * 0.7);
    c.stroke()?;
    Ok(())
}
