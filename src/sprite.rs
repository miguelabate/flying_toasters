//! Sprite blit and the wing clock.
//!
//! Index 0 is transparent. The blit origin is an `f32` truncated toward zero,
//! then clipped to the framebuffer. Nothing is scaled.

use std::time::Duration;

use crate::color::{self, Rgb};
use crate::framebuffer::Framebuffer;

/// Row-major indexed art. `pixels.len()` is `width * height`.
pub struct Sprite {
    pub width: u8,
    pub height: u8,
    /// 0 = transparent. Any other value indexes the palette.
    pub pixels: &'static [u8],
}

/// One full ping-pong cycle (`0-1-2-1`) at speed 1.0.
pub const WING_PERIOD: Duration = Duration::from_millis(220);

const PING_PONG: [u8; 4] = [0, 1, 2, 1];

/// Wing frame for `elapsed` into a cycle of `period`.
///
/// The index depends only on that clock, not on how many frames have been drawn.
pub fn wing_frame(elapsed: Duration, period: Duration) -> usize {
    let period_ms = period.as_millis().max(1);
    let step = elapsed.as_millis().saturating_mul(4) / period_ms;
    usize::from(PING_PONG[(step % 4) as usize])
}

/// Truncate toward zero. Negative fractions stay on the same side of zero,
/// so `-0.2` stays `0` and `-1.2` becomes `-1`.
pub fn trunc_toward_zero(value: f32) -> i32 {
    value.trunc() as i32
}

/// Draw `sprite` at a subpixel origin. Transparent pixels and clipped pixels
/// leave the framebuffer unchanged.
pub fn blit(fb: &mut Framebuffer, sprite: &Sprite, x: f32, y: f32, palette: &[Rgb]) {
    blit_with_brightness(fb, sprite, x, y, palette, 1.0);
}

/// Like [`blit`], multiplying every opaque color by `brightness` after the palette lookup.
pub fn blit_with_brightness(
    fb: &mut Framebuffer,
    sprite: &Sprite,
    x: f32,
    y: f32,
    palette: &[Rgb],
    brightness: f32,
) {
    debug_assert_eq!(
        sprite.pixels.len(),
        sprite.width as usize * sprite.height as usize
    );
    let origin_x = trunc_toward_zero(x);
    let origin_y = trunc_toward_zero(y);
    let sprite_w = i32::from(sprite.width);
    let sprite_h = i32::from(sprite.height);
    let screen_w = i32::from(fb.pixel_cols());
    let screen_h = i32::from(fb.pixel_rows());
    let stride = sprite.width as usize;

    for sy in 0..sprite_h {
        let py = origin_y + sy;
        if py < 0 || py >= screen_h {
            continue;
        }
        let row = sy as usize * stride;
        for sx in 0..sprite_w {
            let px = origin_x + sx;
            if px < 0 || px >= screen_w {
                continue;
            }
            let index = sprite.pixels[row + sx as usize];
            if index == 0 {
                continue;
            }
            let color = palette
                .get(usize::from(index))
                .copied()
                .unwrap_or(Rgb::BLACK);
            fb.set_pixel(px as u16, py as u16, color::scale_rgb(color, brightness));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(index: u8) -> Sprite {
        Sprite {
            width: 1,
            height: 1,
            pixels: match index {
                1 => &[1],
                _ => &[0],
            },
        }
    }

    /// 4×3 sprite with a transparent hole and a known pixel in each corner region.
    ///
    /// ```text
    /// 1 0 2 0
    /// 0 0 0 3
    /// 4 0 0 0
    /// ```
    fn sample() -> Sprite {
        Sprite {
            width: 4,
            height: 3,
            pixels: &[1, 0, 2, 0, 0, 0, 0, 3, 4, 0, 0, 0],
        }
    }

    fn palette() -> [Rgb; 5] {
        [
            Rgb::BLACK,
            Rgb::new(10, 0, 0),
            Rgb::new(0, 20, 0),
            Rgb::new(0, 0, 30),
            Rgb::new(40, 0, 0),
        ]
    }

    fn filled(cols: u16, rows: u16, color: Rgb) -> Framebuffer {
        let mut fb = Framebuffer::new(cols, rows);
        for y in 0..fb.pixel_rows() {
            for x in 0..fb.pixel_cols() {
                fb.set_pixel(x, y, color);
            }
        }
        fb
    }

    const SENTINEL: Rgb = Rgb::new(9, 9, 9);

    #[test]
    fn transparent_hole_does_not_overwrite_the_destination() {
        // 2×1 cells is a 4×4 pixel buffer, the canvas these blit cases use.
        let mut fb = filled(2, 1, SENTINEL);
        blit(&mut fb, &sample(), 0.0, 0.0, &palette());
        assert_eq!(fb.pixel(0, 0), Rgb::new(10, 0, 0));
        assert_eq!(fb.pixel(1, 0), SENTINEL);
        assert_eq!(fb.pixel(2, 0), Rgb::new(0, 20, 0));
        assert_eq!(fb.pixel(3, 0), SENTINEL);
        assert_eq!(fb.pixel(0, 1), SENTINEL);
        assert_eq!(fb.pixel(1, 1), SENTINEL);
        assert_eq!(fb.pixel(3, 1), Rgb::new(0, 0, 30));
        assert_eq!(fb.pixel(0, 2), Rgb::new(40, 0, 0));
    }

    #[test]
    fn clipping_drops_each_edge() {
        let art = sample();
        let colors = palette();

        let mut left = filled(2, 1, SENTINEL);
        blit(&mut left, &art, -2.0, 0.0, &colors);
        assert_eq!(left.pixel(0, 0), Rgb::new(0, 20, 0), "sprite x=2 stays");
        assert_eq!(left.pixel(1, 1), Rgb::new(0, 0, 30), "sprite x=3 stays");
        assert_eq!(left.pixel(2, 0), SENTINEL);
        assert_eq!(left.pixel(0, 2), SENTINEL, "sprite x=0 is off the left");

        let mut right = filled(2, 1, SENTINEL);
        blit(&mut right, &art, 3.0, 0.0, &colors);
        assert_eq!(right.pixel(3, 0), Rgb::new(10, 0, 0));
        assert_eq!(right.pixel(3, 2), Rgb::new(40, 0, 0));
        assert_eq!(right.pixel(0, 0), SENTINEL);
        assert_eq!(right.pixel(2, 0), SENTINEL);

        let mut top = filled(2, 1, SENTINEL);
        blit(&mut top, &art, 0.0, -1.0, &colors);
        assert_eq!(top.pixel(3, 0), Rgb::new(0, 0, 30), "sprite y=1 stays");
        assert_eq!(top.pixel(0, 1), Rgb::new(40, 0, 0), "sprite y=2 stays");
        assert_eq!(top.pixel(0, 0), SENTINEL, "sprite y=0 is off the top");
        assert_eq!(top.pixel(2, 0), SENTINEL);

        let mut bottom = filled(2, 1, SENTINEL);
        blit(&mut bottom, &art, 0.0, 3.0, &colors);
        assert_eq!(bottom.pixel(0, 3), Rgb::new(10, 0, 0));
        assert_eq!(bottom.pixel(2, 3), Rgb::new(0, 20, 0));
        assert_eq!(
            bottom.pixel(3, 3),
            SENTINEL,
            "transparent sprite pixel stays"
        );
        assert_eq!(
            bottom.pixel(0, 2),
            SENTINEL,
            "sprite y=1 is past the buffer"
        );
        assert_eq!(bottom.pixel(0, 0), SENTINEL);
    }

    #[test]
    fn fully_offscreen_blit_changes_nothing() {
        let mut fb = filled(2, 1, SENTINEL);
        blit(&mut fb, &sample(), -10.0, -10.0, &palette());
        blit(&mut fb, &sample(), 20.0, 20.0, &palette());
        for y in 0..fb.pixel_rows() {
            for x in 0..fb.pixel_cols() {
                assert_eq!(fb.pixel(x, y), SENTINEL);
            }
        }
    }

    #[test]
    fn origin_truncates_toward_zero() {
        assert_eq!(trunc_toward_zero(1.9), 1);
        assert_eq!(trunc_toward_zero(-0.2), 0);
        assert_eq!(trunc_toward_zero(-1.9), -1);

        let mut fb = filled(2, 1, SENTINEL);
        blit(&mut fb, &dot(1), 1.9, 0.2, &palette());
        assert_eq!(fb.pixel(1, 0), Rgb::new(10, 0, 0));
        assert_eq!(fb.pixel(2, 0), SENTINEL);

        let mut negative = filled(2, 1, SENTINEL);
        blit(&mut negative, &dot(1), -0.9, 0.0, &palette());
        assert_eq!(negative.pixel(0, 0), Rgb::new(10, 0, 0));
        blit(&mut negative, &dot(1), -1.2, 0.0, &palette());
        assert_eq!(negative.pixel(0, 0), Rgb::new(10, 0, 0));
        assert_eq!(negative.pixel(1, 0), SENTINEL);
    }

    #[test]
    fn wing_ping_pong_follows_the_wall_clock() {
        let period = WING_PERIOD;
        let samples = [
            (0, 0),
            (54, 0),
            (55, 1),
            (109, 1),
            (110, 2),
            (164, 2),
            (165, 1),
            (219, 1),
            (220, 0),
            (220 + 110, 2),
        ];
        for (ms, expected) in samples {
            let elapsed = Duration::from_millis(ms);
            assert_eq!(wing_frame(elapsed, period), expected, "{ms} ms");
            assert_eq!(wing_frame(elapsed, period), wing_frame(elapsed, period));
        }

        let slower = Duration::from_millis(400);
        assert_eq!(wing_frame(Duration::from_millis(0), slower), 0);
        assert_eq!(wing_frame(Duration::from_millis(100), slower), 1);
        assert_eq!(wing_frame(Duration::from_millis(200), slower), 2);
        assert_eq!(wing_frame(Duration::from_millis(300), slower), 1);
        assert_eq!(wing_frame(Duration::from_millis(400), slower), 0);
    }
}
