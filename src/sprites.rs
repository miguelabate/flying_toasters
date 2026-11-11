//! Original toaster and toast art.
//!
//! Side-view toaster facing left, about 18×12. Three wing poses share one
//! body: outline, top highlight, slot, dark belly, and a side lever. The
//! toast is a plain slice with a crust and a lighter crumb. Nothing here is
//! traced from an existing screensaver.

use crate::color::Rgb;
use crate::sprite::Sprite;

const fn flatten_18x12(rows: [[u8; 18]; 12]) -> [u8; 216] {
    let mut out = [0u8; 216];
    let mut y = 0;
    while y < 12 {
        let mut x = 0;
        while x < 18 {
            out[y * 18 + x] = rows[y][x];
            x += 1;
        }
        y += 1;
    }
    out
}

const fn flatten_8x6(rows: [[u8; 8]; 6]) -> [u8; 48] {
    let mut out = [0u8; 48];
    let mut y = 0;
    while y < 6 {
        let mut x = 0;
        while x < 8 {
            out[y * 8 + x] = rows[y][x];
            x += 1;
        }
        y += 1;
    }
    out
}

/// Spec palette. Index 0 is unused; blit skips it.
pub const PALETTE: [Rgb; 10] = [
    Rgb::BLACK,
    Rgb::new(0x1C, 0x1C, 0x1F),
    Rgb::new(0x5C, 0x61, 0x68),
    Rgb::new(0x8E, 0x93, 0x9A),
    Rgb::new(0xE4, 0xE7, 0xEB),
    Rgb::new(0xC8, 0xC2, 0xB4),
    Rgb::new(0xF4, 0xF1, 0xEA),
    Rgb::new(0x8A, 0x4E, 0x1A),
    Rgb::new(0xC4, 0x7A, 0x32),
    Rgb::new(0xE0, 0xA4, 0x5A),
];

// Wing up. The wing stands above the body.
const TOASTER_UP_PIXELS: [u8; 216] = flatten_18x12([
    [0, 0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 5, 6, 6, 6, 6, 6, 6, 5, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 6, 6, 5, 5, 5, 5, 5, 6, 6, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 6, 5, 5, 5, 5, 5, 6, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 1, 0, 0],
    [0, 0, 0, 0, 0, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 1, 1],
    [0, 0, 0, 0, 0, 1, 3, 1, 1, 1, 1, 1, 1, 1, 3, 1, 2, 1],
    [0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
]);

// Wing level. It sticks out to the left, the direction of travel.
const TOASTER_LEVEL_PIXELS: [u8; 216] = flatten_18x12([
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0],
    [5, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0],
    [0, 6, 5, 5, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 1, 0, 0],
    [0, 0, 0, 0, 0, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 1, 1],
    [0, 0, 0, 0, 0, 1, 3, 1, 1, 1, 1, 1, 1, 1, 3, 1, 2, 1],
    [0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
]);

// Wing down. It hangs in front of the left side of the body.
const TOASTER_DOWN_PIXELS: [u8; 216] = flatten_18x12([
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 6, 6, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 6, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [6, 6, 6, 6, 6, 6, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [5, 5, 5, 5, 5, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 1, 0, 0],
    [5, 5, 5, 5, 5, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 1, 1],
    [5, 5, 5, 5, 0, 1, 3, 1, 1, 1, 1, 1, 1, 1, 3, 1, 2, 1],
    [5, 6, 5, 5, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0],
    [0, 5, 5, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
]);

const TOAST_PIXELS: [u8; 48] = flatten_8x6([
    [0, 7, 7, 7, 7, 7, 7, 0],
    [7, 7, 8, 8, 8, 8, 7, 7],
    [7, 8, 9, 9, 9, 9, 8, 7],
    [7, 8, 9, 9, 9, 9, 8, 7],
    [7, 7, 8, 8, 8, 8, 7, 7],
    [0, 7, 7, 7, 7, 7, 7, 0],
]);

pub const TOASTER_UP: Sprite = Sprite {
    width: 18,
    height: 12,
    pixels: &TOASTER_UP_PIXELS,
};

pub const TOASTER_LEVEL: Sprite = Sprite {
    width: 18,
    height: 12,
    pixels: &TOASTER_LEVEL_PIXELS,
};

pub const TOASTER_DOWN: Sprite = Sprite {
    width: 18,
    height: 12,
    pixels: &TOASTER_DOWN_PIXELS,
};

/// Ping-pong order is `0, 1, 2, 1`, so index 2 is the down pose.
pub const TOASTER: [&Sprite; 3] = [&TOASTER_UP, &TOASTER_LEVEL, &TOASTER_DOWN];

pub const TOAST: Sprite = Sprite {
    width: 8,
    height: 6,
    pixels: &TOAST_PIXELS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::ansi256;

    fn silhouette_diff(a: &Sprite, b: &Sprite) -> usize {
        a.pixels
            .iter()
            .zip(b.pixels)
            .filter(|(left, right)| (**left == 0) != (**right == 0))
            .count()
    }

    fn fits(sprite: &Sprite, max_width: usize, max_height: usize) {
        let width = usize::from(sprite.width);
        let height = usize::from(sprite.height);
        assert!(width <= max_width && height <= max_height);
        assert_eq!(sprite.pixels.len(), width * height);
    }

    #[test]
    fn art_stays_inside_the_caps_and_its_own_palette() {
        for frame in TOASTER {
            fits(frame, 20, 14);
            assert!(frame.pixels.iter().all(|index| *index <= 6));
            assert!(frame.pixels.contains(&1), "outline");
            assert!(frame.pixels.contains(&4), "highlight");
            assert!(frame.pixels.contains(&2), "dark belly or lever");
        }
        fits(&TOAST, 10, 8);
        assert!(TOAST
            .pixels
            .iter()
            .all(|index| *index == 0 || (7..=9).contains(index)));
        assert!(!TOAST.pixels.contains(&5) && !TOAST.pixels.contains(&6));
        assert_eq!(TOASTER[0].width, TOASTER[1].width);
        assert_eq!(TOASTER[1].height, TOASTER[2].height);
    }

    #[test]
    fn wing_poses_change_the_silhouette() {
        assert!(silhouette_diff(TOASTER[0], TOASTER[1]) >= 20);
        assert!(silhouette_diff(TOASTER[1], TOASTER[2]) >= 20);
        assert!(silhouette_diff(TOASTER[0], TOASTER[2]) >= 20);
        // The slot and the side lever stay put while the wing moves.
        assert_eq!(TOASTER[0].pixels[8 * 18 + 10], 1);
        assert_eq!(TOASTER[1].pixels[8 * 18 + 10], 1);
        assert_eq!(TOASTER[2].pixels[8 * 18 + 10], 1);
        assert_eq!(TOASTER[0].pixels[7 * 18 + 17], 1);
        assert_eq!(TOASTER[2].pixels[7 * 18 + 17], 1);
    }

    #[test]
    fn palette_matches_the_spec_and_stays_distinct_in_ansi256() {
        assert_eq!(PALETTE[1], Rgb::new(0x1C, 0x1C, 0x1F));
        assert_eq!(PALETTE[3], Rgb::new(0x8E, 0x93, 0x9A));
        assert_eq!(PALETTE[6], Rgb::new(0xF4, 0xF1, 0xEA));
        assert_eq!(PALETTE[7], Rgb::new(0x8A, 0x4E, 0x1A));
        assert_eq!(PALETTE[8], Rgb::new(0xC4, 0x7A, 0x32));
        assert_eq!(PALETTE[9], Rgb::new(0xE0, 0xA4, 0x5A));
        assert_ne!(ansi256(PALETTE[3]), ansi256(PALETTE[8]));
        assert_ne!(ansi256(PALETTE[6]), ansi256(PALETTE[9]));
        assert_ne!(ansi256(PALETTE[7]), ansi256(PALETTE[2]));
    }
}
