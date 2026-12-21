//! sRGB colors, logical sizes and motion policy. Pixel snapping happens at projection.
use crate::scene::Color;
use std::time::Duration;

const fn rgb(n: u32) -> Color {
    [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255]
}
pub const PAPER: Color = rgb(0x111214);
pub const PANEL: Color = rgb(0x18191d);
pub const RAISED: Color = rgb(0x202228);
pub const TEXT: Color = rgb(0xe8e9ec);
pub const MUTED: Color = rgb(0xadb1bc);
pub const QUIET: Color = rgb(0x969ca9);
pub const LINE: Color = rgb(0x34373e);
pub const HOVER: Color = rgb(0x30343c);
pub const PRESSED: Color = rgb(0x393e49);
pub const ACCENT: Color = rgb(0x9cb8fe);
pub const SUCCESS: Color = rgb(0x83cfac);
pub const WARNING: Color = rgb(0xe1bd83);
pub const ERROR: Color = rgb(0xff9996);
pub const SELECT: Color = rgb(0x344f79);
pub const INACTIVE: Color = rgb(0x343c49);
pub const FOCUS: Color = ACCENT;
/// Optional high-contrast presentation. Keep the existing glyph masks,
/// untinted color glyphs, alpha overlays and document decorations intact.
pub fn high_contrast(color: Color) -> Color {
    match color {
        PAPER | PANEL | RAISED => rgb(0),
        TEXT => rgb(0xffffff),
        QUIET | MUTED => rgb(0xe2e2e2),
        ACCENT => rgb(0x80eaff),
        LINE => rgb(0xa0a0a0),
        HOVER => rgb(0x303030),
        PRESSED => rgb(0x454545),
        SELECT => rgb(0x1665b3),
        INACTIVE => rgb(0x606060),
        _ => color,
    }
}
pub const SPACE: [f32; 8] = [2., 4., 6., 8., 12., 16., 24., 32.];
pub const TOOLTIP: Duration = Duration::from_millis(560);
pub const NOTICE: Duration = Duration::from_secs(4);
pub const BLINK: Duration = Duration::from_millis(550);

pub const RULE: f32 = 1.;
pub const RAIL: f32 = 10.;
pub const HEADER: f32 = 38.;
pub const FOOTER: f32 = 26.;
pub const ITEM: f32 = 29.;
pub const MIN_THUMB: f32 = 24.;
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Type {
    Body,
    Small,
    Title,
    Brand,
    Mono,
}
impl Type {
    pub fn metrics(self) -> (f32, u16, &'static str) {
        let ui = if cfg!(windows) {
            "Segoe UI"
        } else if cfg!(target_os = "macos") {
            "Helvetica Neue"
        } else {
            "DejaVu Sans"
        };
        match self {
            Self::Body => (13., 400, ui),
            Self::Small => (12., 400, ui),
            Self::Title => (21., 600, ui),
            Self::Brand => (14., 700, ui),
            Self::Mono => (12., 400, ""),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: Color) -> f32 {
        let [r, g, b, _] = c.map(|v| {
            let x = v as f32 / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        });
        r * 0.2126 + g * 0.7152 + b * 0.0722
    }
    #[test]
    fn extra_contrast_retains_text_focus_selection_and_color_glyphs() {
        let ratio =
            |a, b| (luminance(high_contrast(a)) + 0.05) / (luminance(high_contrast(b)) + 0.05);
        for fg in [TEXT, QUIET, MUTED, ERROR, WARNING, SUCCESS, ACCENT] {
            assert!(ratio(fg, RAISED) >= 7.);
        }
        for bg in [SELECT, INACTIVE] {
            assert!(ratio(bg, PAPER) >= 3. && ratio(TEXT, bg) >= 4.5);
        }
        assert!(ratio(FOCUS, PRESSED) >= 3.);
        assert_eq!(high_contrast([255; 4]), [255; 4]);
        assert_eq!(high_contrast([0, 0, 0, 125]), [0, 0, 0, 125]);
    }
    #[test]
    fn contrast() {
        for (fg, bg) in [
            (TEXT, PAPER),
            (QUIET, PANEL),
            (MUTED, RAISED),
            (ACCENT, PAPER),
            (TEXT, SELECT),
            (ERROR, RAISED),
            (WARNING, PANEL),
            (SUCCESS, PANEL),
            (ACCENT, PRESSED),
        ] {
            let ratio = (luminance(fg) + 0.05) / (luminance(bg) + 0.05);
            assert!(ratio >= 4.5, "{fg:?}/{bg:?}: {ratio}");
        }
    }
}
