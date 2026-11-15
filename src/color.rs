//! RGB colors, the 256-color fallback, and which one a frame should use.
//!
//! `TERM` is ignored. `--color auto` is truecolor only when `COLORTERM`
//! contains `truecolor` or `24bit`.

/// One framebuffer pixel. `0,0,0` is explicit black, not "default background".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// How a frame encodes SGR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    /// `38;2;r;g;b` / `48;2;r;g;b`.
    Truecolor,
    /// xterm cube plus gray ramp.
    Ansi256,
}

/// `--color auto`: truecolor only when `COLORTERM` says so.
pub fn detect_color_mode(colorterm: Option<&str>) -> ColorMode {
    match colorterm {
        Some(value) if value.contains("truecolor") || value.contains("24bit") => {
            ColorMode::Truecolor
        }
        _ => ColorMode::Ansi256,
    }
}

/// Map RGB onto the xterm 256-color cube and gray ramp.
///
/// Near-black (`avg <= 3`) is cube index 16. Gray 232 is `#080808`, which
/// would tint a black background.
pub fn ansi256(color: Rgb) -> u8 {
    let r = u16::from(color.r);
    let g = u16::from(color.g);
    let b = u16::from(color.b);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let spread = max - min;
    let avg = (r + g + b) / 3;
    if spread < 10 {
        if avg <= 3 {
            16
        } else {
            let step = avg.saturating_sub(8) / 10;
            let step = if step > 23 { 23 } else { step };
            232 + step as u8
        }
    } else {
        16 + 36 * quantize(r) + 6 * quantize(g) + quantize(b)
    }
}

fn quantize(channel: u16) -> u8 {
    (channel * 5 / 255) as u8
}

/// Scale a channel by `brightness`. `1.0` stays exact. Other factors use
/// thousandths so `0.65` does not drift with binary floating point.
pub fn scale_channel(channel: u8, brightness: f32) -> u8 {
    if brightness >= 1.0 {
        return channel;
    }
    if brightness <= 0.0 {
        return 0;
    }
    let milli = (brightness * 1000.0).round().clamp(0.0, 1000.0) as u32;
    let value = (u32::from(channel) * milli + 500) / 1000;
    value.min(255) as u8
}

pub fn scale_rgb(color: Rgb, brightness: f32) -> Rgb {
    Rgb::new(
        scale_channel(color.r, brightness),
        scale_channel(color.g, brightness),
        scale_channel(color.b, brightness),
    )
}

/// Append the numeric SGR parameters for one plane (`38` or `48`), without the CSI or `m`.
pub fn write_sgr_params(out: &mut String, foreground: bool, color: Rgb, mode: ColorMode) {
    use std::fmt::Write;

    let plane = if foreground { "38" } else { "48" };
    match mode {
        ColorMode::Truecolor => {
            let _ = write!(out, "{plane};2;{};{};{}", color.r, color.g, color.b);
        }
        ColorMode::Ansi256 => {
            let _ = write!(out, "{plane};5;{}", ansi256(color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_layer_brightness_dims_a_color() {
        let full = Rgb::new(150, 156, 158);
        let dim = scale_rgb(full, 0.65);
        assert_eq!(dim, Rgb::new(98, 101, 103));
        assert_eq!(scale_rgb(full, 1.0), full);
        assert_ne!(ansi256(full), ansi256(dim));
    }

    #[test]
    fn ansi256_locked_vectors() {
        assert_eq!(ansi256(Rgb::new(0, 0, 0)), 16);
        assert_eq!(ansi256(Rgb::new(255, 255, 255)), 255);
        assert_eq!(ansi256(Rgb::new(255, 0, 0)), 196);
        assert_eq!(ansi256(Rgb::new(128, 128, 128)), 244);
    }

    #[test]
    fn near_black_stays_cube_black_and_gray_ramp_starts_after() {
        assert_eq!(ansi256(Rgb::new(3, 3, 3)), 16);
        assert_eq!(ansi256(Rgb::new(4, 4, 4)), 232);
        assert_eq!(ansi256(Rgb::new(18, 18, 18)), 233);
    }

    #[test]
    fn auto_detect_follows_colorterm_only() {
        assert_eq!(detect_color_mode(None), ColorMode::Ansi256);
        assert_eq!(detect_color_mode(Some("")), ColorMode::Ansi256);
        assert_eq!(
            detect_color_mode(Some("xterm-256color")),
            ColorMode::Ansi256
        );
        assert_eq!(detect_color_mode(Some("truecolor")), ColorMode::Truecolor);
        assert_eq!(detect_color_mode(Some("gnome-24bit")), ColorMode::Truecolor);
    }

    #[test]
    fn truecolor_sgr_for_a_known_rgb() {
        let mut out = String::new();
        write_sgr_params(&mut out, true, Rgb::new(10, 20, 30), ColorMode::Truecolor);
        assert_eq!(out, "38;2;10;20;30");
        out.clear();
        write_sgr_params(&mut out, false, Rgb::BLACK, ColorMode::Truecolor);
        assert_eq!(out, "48;2;0;0;0");
    }

    #[test]
    fn ansi256_sgr_uses_the_cube_index() {
        let mut out = String::new();
        write_sgr_params(&mut out, true, Rgb::new(255, 0, 0), ColorMode::Ansi256);
        assert_eq!(out, "38;5;196");
    }
}
