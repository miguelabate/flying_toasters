//! Braille-dot framebuffer.
//!
//! A cell is a 2×4 subpixel grid, encoded as one Unicode braille character
//! (U+2800–U+28FF). A lit dot is any pixel that is not `#000000`. The cell's
//! single foreground is the integer average of those lit dots; the background
//! stays explicit black. Only cells that changed since the previous frame are
//! written. The braille pattern is part of the diff key, so a same-color cell
//! with a different dot pattern is still rewritten.
//!
//! Pixel buffers, both cell buffers, and the output `String` are reused.
//! [`Framebuffer::resize`] is what reallocates, and it invalidates the previous
//! frame so the next present is a full paint.

use std::fmt::Write;

use crate::color::{self, ColorMode, Rgb};

/// One presented cell. `unset` marks a buffer slot that has never been shown,
/// so the first frame paints every cell, including black ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    fg: Rgb,
    bg: Rgb,
    /// Braille dot bits in U+2800. Included in equality so a pattern change
    /// rewrites the cell even when the averaged color matches.
    pattern: u8,
    unset: bool,
}

impl Cell {
    const UNSET: Self = Self {
        fg: Rgb::BLACK,
        bg: Rgb::BLACK,
        pattern: 0,
        unset: true,
    };
}

/// Bytes reserved per cell so a full truecolor repaint does not allocate.
///
/// Worst case is a CUP (≤14), a truecolor SGR (≤36), and one braille glyph (3).
const BYTES_PER_CELL: usize = 64;

/// Standard braille dot bits for a 2×4 cell.
///
/// ```text
/// (0,0)=dot1 0x01    (1,0)=dot4 0x08
/// (0,1)=dot2 0x02    (1,1)=dot5 0x10
/// (0,2)=dot3 0x04    (1,2)=dot6 0x20
/// (0,3)=dot7 0x40    (1,3)=dot8 0x80
/// ```
const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// Pixel buffer plus the two cell buffers the diff swaps.
pub struct Framebuffer {
    cols: u16,
    rows: u16,
    pixels: Vec<Rgb>,
    /// Cells shown by the previous `present`.
    front: Vec<Cell>,
    /// Cells encoded from the current pixels.
    back: Vec<Cell>,
    output: String,
}

impl Framebuffer {
    pub fn new(cols: u16, rows: u16) -> Self {
        let cells = usize::from(cols) * usize::from(rows);
        let mut output = String::new();
        reserve_output(&mut output, cells);
        Self {
            cols,
            rows,
            pixels: vec![Rgb::BLACK; pixel_len(cols, rows)],
            front: vec![Cell::UNSET; cells],
            back: vec![Cell::UNSET; cells],
            output,
        }
    }

    /// Rebuild the buffers for a new terminal size and full-paint the next frame.
    ///
    /// Same-size calls still invalidate, so a resize event cannot leave a
    /// partial diff against a cleared terminal. Does not panic on `0`.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        if self.cols == cols && self.rows == rows {
            self.front.fill(Cell::UNSET);
            return;
        }
        self.cols = cols;
        self.rows = rows;
        let cells = usize::from(cols) * usize::from(rows);
        self.pixels.clear();
        self.pixels.resize(pixel_len(cols, rows), Rgb::BLACK);
        self.front.clear();
        self.front.resize(cells, Cell::UNSET);
        self.back.clear();
        self.back.resize(cells, Cell::UNSET);
        self.output.clear();
        reserve_output(&mut self.output, cells);
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    /// Pixel width. Cell `col` covers pixels `col * 2` and `col * 2 + 1`.
    pub fn pixel_cols(&self) -> u16 {
        self.cols.saturating_mul(2)
    }

    /// Pixel height. Cell `row` covers pixels `row * 4 .. row * 4 + 4`.
    pub fn pixel_rows(&self) -> u16 {
        self.rows.saturating_mul(4)
    }

    /// Reused scratch buffer for a caller that writes outside `present`.
    pub fn output_buf(&mut self) -> &mut String {
        &mut self.output
    }

    /// Fill the pixel buffer with explicit black. Does not allocate.
    pub fn clear(&mut self) {
        self.pixels.fill(Rgb::BLACK);
    }

    pub fn set_pixel(&mut self, x: u16, y: u16, color: Rgb) {
        if let Some(index) = self.pixel_index(x, y) {
            self.pixels[index] = color;
        }
    }

    #[cfg(test)]
    pub fn pixel(&self, x: u16, y: u16) -> Rgb {
        self.pixel_index(x, y)
            .map(|index| self.pixels[index])
            .unwrap_or(Rgb::BLACK)
    }

    fn pixel_index(&self, x: u16, y: u16) -> Option<usize> {
        if x >= self.pixel_cols() || y >= self.pixel_rows() {
            return None;
        }
        Some(y as usize * self.pixel_cols() as usize + x as usize)
    }

    /// Encode, diff into the reused string, and swap the cell buffers.
    ///
    /// An unchanged frame returns an empty string: no synchronized-update
    /// markers and no `CSI 2 J`. Does not allocate; [`Self::resize`] is what
    /// grows the buffers.
    pub fn present(&mut self, mode: ColorMode) -> &str {
        self.encode();
        self.output.clear();
        diff_write(
            &mut self.output,
            &self.back,
            &self.front,
            self.cols as usize,
            mode,
        );
        std::mem::swap(&mut self.front, &mut self.back);
        &self.output
    }

    /// Braille text of the current pixels, one terminal row per line.
    ///
    /// Test and preview helper. Does not affect the diff buffers' front.
    #[cfg(test)]
    pub fn plain_braille(&mut self) -> String {
        self.encode();
        let cols = self.cols as usize;
        let mut out = String::new();
        for row in 0..self.rows as usize {
            for col in 0..cols {
                out.push(braille_char(self.back[row * cols + col].pattern));
            }
            out.push('\n');
        }
        out
    }

    fn encode(&mut self) {
        let cols = self.cols as usize;
        let rows = self.rows as usize;
        let pixel_cols = self.pixel_cols() as usize;
        let pixel_rows = self.pixel_rows() as usize;
        let pixels = &self.pixels;
        let back = &mut self.back;
        for row in 0..rows {
            let origin_y = row * 4;
            if origin_y + 3 >= pixel_rows {
                break;
            }
            for col in 0..cols {
                let origin_x = col * 2;
                if origin_x + 1 >= pixel_cols {
                    break;
                }
                let (pattern, fg) = encode_cell(pixels, pixel_cols, origin_x, origin_y);
                back[row * cols + col] = Cell {
                    fg,
                    bg: Rgb::BLACK,
                    pattern,
                    unset: false,
                };
            }
        }
    }
}

fn pixel_len(cols: u16, rows: u16) -> usize {
    usize::from(cols.saturating_mul(2)).saturating_mul(usize::from(rows.saturating_mul(4)))
}

/// Average of the lit dots in one cell, plus the braille bit pattern.
///
/// A dot is lit when its pixel is not `#000000`. Each channel of the
/// foreground is `sum / count` using integer division (truncation toward
/// zero). Unlit dots are excluded from the average. An all-black cell is
/// pattern 0 (U+2800) and explicit black.
fn encode_cell(pixels: &[Rgb], stride: usize, origin_x: usize, origin_y: usize) -> (u8, Rgb) {
    let mut pattern = 0u8;
    let mut sum_r = 0u16;
    let mut sum_g = 0u16;
    let mut sum_b = 0u16;
    let mut lit = 0u16;
    for dy in 0..4 {
        for dx in 0..2 {
            let color = pixels[(origin_y + dy) * stride + origin_x + dx];
            if color == Rgb::BLACK {
                continue;
            }
            pattern |= BRAILLE_BITS[dy][dx];
            sum_r += u16::from(color.r);
            sum_g += u16::from(color.g);
            sum_b += u16::from(color.b);
            lit += 1;
        }
    }
    if lit == 0 {
        return (0, Rgb::BLACK);
    }
    let fg = Rgb::new(
        (sum_r / lit) as u8,
        (sum_g / lit) as u8,
        (sum_b / lit) as u8,
    );
    (pattern, fg)
}

fn braille_char(pattern: u8) -> char {
    // U+2800..=U+28FF are all assigned. The offset cannot fail.
    char::from_u32(0x2800 + u32::from(pattern)).unwrap_or('\u{2800}')
}

fn reserve_output(output: &mut String, cells: usize) {
    output.reserve(16 + cells.saturating_mul(BYTES_PER_CELL));
}

fn diff_write(out: &mut String, next: &[Cell], prev: &[Cell], cols: usize, mode: ColorMode) {
    if cols == 0 {
        return;
    }
    let mut cursor: Option<(usize, usize)> = None;
    let mut last_fg: Option<Rgb> = None;
    let mut last_bg: Option<Rgb> = None;
    let mut started = false;

    for (index, cell) in next.iter().enumerate() {
        if cell.unset || prev.get(index) == Some(cell) {
            continue;
        }
        if !started {
            out.push_str("\u{1b}[?2026h");
            started = true;
        }
        let row = index / cols;
        let col = index % cols;
        // The cursor is only known while a run stays on the same row. Writing
        // the last column would wrap or scroll depending on the terminal.
        if cursor != Some((row, col)) {
            let _ = write!(out, "\u{1b}[{};{}H", row + 1, col + 1);
        }
        write_sgr(out, cell.fg, cell.bg, &mut last_fg, &mut last_bg, mode);
        out.push(braille_char(cell.pattern));
        if col + 1 == cols {
            cursor = None;
        } else {
            cursor = Some((row, col + 1));
        }
    }
    if started {
        out.push_str("\u{1b}[?2026l");
    }
}

fn write_sgr(
    out: &mut String,
    fg: Rgb,
    bg: Rgb,
    last_fg: &mut Option<Rgb>,
    last_bg: &mut Option<Rgb>,
    mode: ColorMode,
) {
    let fg_changed = *last_fg != Some(fg);
    let bg_changed = *last_bg != Some(bg);
    if !fg_changed && !bg_changed {
        return;
    }
    out.push_str("\u{1b}[");
    if fg_changed {
        color::write_sgr_params(out, true, fg, mode);
        *last_fg = Some(fg);
    }
    if bg_changed {
        if fg_changed {
            out.push(';');
        }
        color::write_sgr_params(out, false, bg, mode);
        *last_bg = Some(bg);
    }
    out.push('m');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn present(fb: &mut Framebuffer, mode: ColorMode) -> String {
        fb.present(mode).to_string()
    }

    fn braille_chars(frame: &str) -> usize {
        frame
            .chars()
            .filter(|ch| ('\u{2800}'..='\u{28FF}').contains(ch))
            .count()
    }

    fn glyph(bits: u8) -> char {
        braille_char(bits)
    }

    #[test]
    fn braille_bits_follow_the_standard_dot_numbering() {
        let cases = [
            (0u16, 0u16, 0x01u8),
            (1, 0, 0x08),
            (0, 1, 0x02),
            (1, 1, 0x10),
            (0, 2, 0x04),
            (1, 2, 0x20),
            (0, 3, 0x40),
            (1, 3, 0x80),
        ];
        for (x, y, bit) in cases {
            let mut fb = Framebuffer::new(1, 1);
            fb.set_pixel(x, y, Rgb::new(255, 0, 0));
            let frame = present(&mut fb, ColorMode::Truecolor);
            assert_eq!(braille_chars(&frame), 1, "{frame:?}");
            assert!(
                frame.contains(glyph(bit)),
                "pixel ({x},{y}) should be bit {bit:#x}: {frame:?}"
            );
            assert!(frame.contains("38;2;255;0;0"), "{frame:?}");
            assert!(frame.contains("48;2;0;0;0"), "{frame:?}");
            assert!(frame.starts_with("\u{1b}[?2026h"), "{frame:?}");
            assert!(frame.ends_with("\u{1b}[?2026l"), "{frame:?}");
        }
    }

    #[test]
    fn eight_lit_dots_are_u28ff_and_average_the_lit_colors() {
        let mut fb = Framebuffer::new(1, 1);
        // Two colors, four pixels each. Mean is exact.
        for dy in 0..4 {
            fb.set_pixel(0, dy, Rgb::new(10, 20, 30));
            fb.set_pixel(1, dy, Rgb::new(20, 40, 50));
        }
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert!(frame.contains(glyph(0xFF)), "{frame:?}");
        assert!(frame.contains("38;2;15;30;40"), "{frame:?}");
    }

    #[test]
    fn lit_dot_average_truncates_and_ignores_black() {
        let mut fb = Framebuffer::new(1, 1);
        fb.set_pixel(0, 0, Rgb::new(10, 20, 30));
        fb.set_pixel(1, 0, Rgb::new(13, 23, 31));
        fb.set_pixel(0, 1, Rgb::BLACK);
        fb.set_pixel(1, 3, Rgb::new(1, 2, 3));
        // Lit sums are 24, 45, 64 over 3 dots → 8, 15, 21. Bits 0x01|0x08|0x80.
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert!(frame.contains("38;2;8;15;21"), "{frame:?}");
        assert!(frame.contains(glyph(0x01 | 0x08 | 0x80)), "{frame:?}");
        assert!(!frame.contains("\u{1b}[0m"), "{frame:?}");
    }

    #[test]
    fn black_cells_use_explicit_black_braille() {
        let mut fb = Framebuffer::new(1, 1);
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert!(frame.contains("38;2;0;0;0"), "{frame:?}");
        assert!(frame.contains("48;2;0;0;0"), "{frame:?}");
        assert!(frame.contains('\u{2800}'), "{frame:?}");
        assert!(!frame.contains("\u{1b}[0m"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[2J"), "{frame:?}");
    }

    #[test]
    fn same_color_different_pattern_is_rewritten() {
        let mut fb = Framebuffer::new(1, 1);
        fb.set_pixel(0, 0, Rgb::new(200, 100, 50));
        let first = present(&mut fb, ColorMode::Truecolor);
        assert!(first.contains(glyph(0x01)), "{first:?}");

        fb.clear();
        fb.set_pixel(1, 2, Rgb::new(200, 100, 50));
        let second = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(braille_chars(&second), 1, "{second:?}");
        assert!(second.contains(glyph(0x20)), "{second:?}");
        assert!(second.contains("38;2;200;100;50"), "{second:?}");
    }

    #[test]
    fn unchanged_frame_writes_nothing() {
        let mut fb = Framebuffer::new(3, 2);
        fb.set_pixel(2, 3, Rgb::new(255, 0, 0));
        assert!(!present(&mut fb, ColorMode::Truecolor).is_empty());
        assert!(present(&mut fb, ColorMode::Truecolor).is_empty());
    }

    #[test]
    fn one_changed_cell_does_not_rewrite_an_unchanged_run() {
        let mut fb = Framebuffer::new(3, 1);
        let _ = present(&mut fb, ColorMode::Truecolor);
        // Cell column 1 covers pixels x = 2 and x = 3.
        fb.set_pixel(2, 0, Rgb::new(255, 0, 0));
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(braille_chars(&frame), 1, "{frame:?}");
        assert!(frame.contains("\u{1b}[1;2H"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[1;1H"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[1;3H"), "{frame:?}");
        assert!(frame.contains("38;2;255;0;0"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[2J"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[0m"), "{frame:?}");
    }

    #[test]
    fn a_gap_emits_cup_and_a_run_does_not() {
        let mut fb = Framebuffer::new(3, 1);
        let _ = present(&mut fb, ColorMode::Truecolor);

        fb.set_pixel(0, 0, Rgb::new(255, 0, 0));
        fb.set_pixel(2, 0, Rgb::new(0, 255, 0));
        let run = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(braille_chars(&run), 2, "{run:?}");
        // One CUP, then both cells. The SGR between them is only the new foreground.
        assert_eq!(run.matches('H').count(), 1, "{run:?}");
        assert!(run.contains("\u{1b}[1;1H"), "{run:?}");
        assert!(run.contains("38;2;0;255;0"), "{run:?}");
        let fg_green = run.find("38;2;0;255;0").expect("green foreground");
        assert!(
            !run[fg_green..].contains("48;2;"),
            "unchanged background should not be rewritten: {run:?}"
        );

        fb.clear();
        let _ = present(&mut fb, ColorMode::Truecolor);
        fb.set_pixel(0, 0, Rgb::new(0, 0, 255));
        fb.set_pixel(4, 0, Rgb::new(0, 0, 255));
        let gap = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(braille_chars(&gap), 2, "{gap:?}");
        assert!(gap.contains("\u{1b}[1;1H"), "{gap:?}");
        assert!(gap.contains("\u{1b}[1;3H"), "{gap:?}");
        assert!(!gap.contains("\u{1b}[1;2H"), "{gap:?}");
    }

    #[test]
    fn first_frame_paints_every_cell_once_per_row() {
        let mut fb = Framebuffer::new(4, 2);
        let frame = present(&mut fb, ColorMode::Ansi256);
        assert_eq!(braille_chars(&frame), 8, "{frame:?}");
        assert!(frame.contains("38;5;16"), "{frame:?}");
        assert!(frame.contains("48;5;16"), "{frame:?}");
        assert!(frame.contains("\u{1b}[1;1H"), "{frame:?}");
        assert!(frame.contains("\u{1b}[2;1H"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[1;2H"), "{frame:?}");
    }

    #[test]
    fn resize_full_paints_the_next_frame_without_a_clear() {
        let mut fb = Framebuffer::new(3, 1);
        assert_eq!(braille_chars(&present(&mut fb, ColorMode::Truecolor)), 3);
        assert!(present(&mut fb, ColorMode::Truecolor).is_empty());

        fb.resize(3, 1);
        let same = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(
            braille_chars(&same),
            3,
            "same-size resize still full-paints: {same:?}"
        );
        assert!(!same.contains("\u{1b}[2J"), "{same:?}");

        fb.set_pixel(0, 0, Rgb::new(9, 8, 7));
        fb.resize(4, 2);
        assert_eq!(fb.cols(), 4);
        assert_eq!(fb.rows(), 2);
        assert_eq!(fb.pixel_cols(), 8);
        assert_eq!(fb.pixel_rows(), 8);
        let grown = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(braille_chars(&grown), 8, "{grown:?}");
        assert!(grown.starts_with("\u{1b}[?2026h"), "{grown:?}");
        assert!(!grown.contains("\u{1b}[2J"), "{grown:?}");
        assert!(
            !grown.contains("38;2;9;8;7"),
            "resize drops the old pixel buffer: {grown:?}"
        );

        fb.resize(0, 0);
        assert!(present(&mut fb, ColorMode::Truecolor).is_empty());
        fb.resize(1, 1);
        assert_eq!(braille_chars(&present(&mut fb, ColorMode::Truecolor)), 1);
    }

    #[test]
    fn pixels_outside_the_buffer_are_clipped() {
        let mut fb = Framebuffer::new(2, 1);
        assert_eq!(fb.pixel_cols(), 4);
        assert_eq!(fb.pixel_rows(), 4);
        fb.set_pixel(5, 0, Rgb::new(1, 2, 3));
        fb.set_pixel(0, 9, Rgb::new(1, 2, 3));
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert!(!frame.contains("38;2;1;2;3"), "{frame:?}");
    }

    #[test]
    fn a_terminal_cell_covers_two_by_four_pixels() {
        let fb = Framebuffer::new(80, 24);
        assert_eq!(fb.pixel_cols(), 160);
        assert_eq!(fb.pixel_rows(), 96);
    }
}
