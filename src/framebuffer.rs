//! Half-block framebuffer.
//!
//! A cell covers two stacked pixels. The top pixel is the foreground of `▀`
//! and the bottom pixel is the background. Only cells that changed since the
//! previous frame are written. Pixel buffers, both cell buffers, and the
//! output `String` are reused. [`Framebuffer::resize`] is what reallocates,
//! and it invalidates the previous frame so the next present is a full paint.

use std::fmt::Write;

use crate::color::{self, ColorMode, Rgb};

/// One presented cell. `unset` marks a buffer slot that has never been shown,
/// so the first frame paints every cell, including black ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    fg: Rgb,
    bg: Rgb,
    unset: bool,
}

impl Cell {
    const UNSET: Self = Self {
        fg: Rgb::BLACK,
        bg: Rgb::BLACK,
        unset: true,
    };
}

/// Bytes reserved per cell so a full truecolor repaint does not allocate.
///
/// Worst case is a CUP (≤14), a truecolor SGR (≤36), and one `▀` (3).
const BYTES_PER_CELL: usize = 64;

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
            pixels: vec![Rgb::BLACK; cells.saturating_mul(2)],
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
        self.pixels.resize(cells.saturating_mul(2), Rgb::BLACK);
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

    pub fn pixel_rows(&self) -> u16 {
        self.rows.saturating_mul(2)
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
        if x >= self.cols || y >= self.pixel_rows() {
            return None;
        }
        Some(y as usize * self.cols as usize + x as usize)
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

    fn encode(&mut self) {
        let cols = self.cols as usize;
        let rows = self.rows as usize;
        for row in 0..rows {
            let top = row * 2;
            let bottom = top + 1;
            for col in 0..cols {
                self.back[row * cols + col] = Cell {
                    fg: self.pixels[top * cols + col],
                    bg: self.pixels[bottom * cols + col],
                    unset: false,
                };
            }
        }
    }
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
        out.push('\u{2580}');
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

    fn half_blocks(frame: &str) -> usize {
        frame.chars().filter(|ch| *ch == '\u{2580}').count()
    }

    #[test]
    fn stacked_pixels_encode_to_one_half_block() {
        let mut fb = Framebuffer::new(1, 1);
        fb.set_pixel(0, 0, Rgb::new(11, 22, 33));
        fb.set_pixel(0, 1, Rgb::new(44, 55, 66));
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(half_blocks(&frame), 1);
        assert!(frame.contains("38;2;11;22;33"), "{frame:?}");
        assert!(frame.contains("48;2;44;55;66"), "{frame:?}");
        assert!(frame.starts_with("\u{1b}[?2026h"), "{frame:?}");
        assert!(frame.ends_with("\u{1b}[?2026l"), "{frame:?}");
    }

    #[test]
    fn black_pixels_use_explicit_black() {
        let mut fb = Framebuffer::new(1, 1);
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert!(frame.contains("38;2;0;0;0"), "{frame:?}");
        assert!(frame.contains("48;2;0;0;0"), "{frame:?}");
        assert!(frame.contains('\u{2580}'), "{frame:?}");
        assert!(!frame.contains("\u{1b}[0m"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[2J"), "{frame:?}");
    }

    #[test]
    fn unchanged_frame_writes_nothing() {
        let mut fb = Framebuffer::new(3, 2);
        fb.set_pixel(1, 1, Rgb::new(255, 0, 0));
        assert!(!present(&mut fb, ColorMode::Truecolor).is_empty());
        assert!(present(&mut fb, ColorMode::Truecolor).is_empty());
    }

    #[test]
    fn one_changed_cell_does_not_rewrite_an_unchanged_run() {
        let mut fb = Framebuffer::new(3, 1);
        let _ = present(&mut fb, ColorMode::Truecolor);
        fb.set_pixel(1, 0, Rgb::new(255, 0, 0));
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(half_blocks(&frame), 1, "{frame:?}");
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
        fb.set_pixel(1, 0, Rgb::new(0, 255, 0));
        let run = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(half_blocks(&run), 2, "{run:?}");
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
        fb.set_pixel(2, 0, Rgb::new(0, 0, 255));
        let gap = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(half_blocks(&gap), 2, "{gap:?}");
        assert!(gap.contains("\u{1b}[1;1H"), "{gap:?}");
        assert!(gap.contains("\u{1b}[1;3H"), "{gap:?}");
        assert!(!gap.contains("\u{2580}\u{2580}"), "{gap:?}");
    }

    #[test]
    fn first_frame_paints_every_cell_once_per_row() {
        let mut fb = Framebuffer::new(4, 2);
        let frame = present(&mut fb, ColorMode::Ansi256);
        assert_eq!(half_blocks(&frame), 8, "{frame:?}");
        assert!(frame.contains("38;5;16"), "{frame:?}");
        assert!(frame.contains("48;5;16"), "{frame:?}");
        assert!(frame.contains("\u{1b}[1;1H"), "{frame:?}");
        assert!(frame.contains("\u{1b}[2;1H"), "{frame:?}");
        assert!(!frame.contains("\u{1b}[1;2H"), "{frame:?}");
    }

    #[test]
    fn resize_full_paints_the_next_frame_without_a_clear() {
        let mut fb = Framebuffer::new(3, 1);
        assert_eq!(half_blocks(&present(&mut fb, ColorMode::Truecolor)), 3);
        assert!(present(&mut fb, ColorMode::Truecolor).is_empty());

        fb.resize(3, 1);
        let same = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(
            half_blocks(&same),
            3,
            "same-size resize still full-paints: {same:?}"
        );
        assert!(!same.contains("\u{1b}[2J"), "{same:?}");

        fb.set_pixel(0, 0, Rgb::new(9, 8, 7));
        fb.resize(4, 2);
        assert_eq!(fb.cols(), 4);
        assert_eq!(fb.rows(), 2);
        assert_eq!(fb.pixel_rows(), 4);
        let grown = present(&mut fb, ColorMode::Truecolor);
        assert_eq!(half_blocks(&grown), 8, "{grown:?}");
        assert!(grown.starts_with("\u{1b}[?2026h"), "{grown:?}");
        assert!(!grown.contains("\u{1b}[2J"), "{grown:?}");
        assert!(
            !grown.contains("38;2;9;8;7"),
            "resize drops the old pixel buffer: {grown:?}"
        );

        fb.resize(0, 0);
        assert!(present(&mut fb, ColorMode::Truecolor).is_empty());
        fb.resize(1, 1);
        assert_eq!(half_blocks(&present(&mut fb, ColorMode::Truecolor)), 1);
    }

    #[test]
    fn pixels_outside_the_buffer_are_clipped() {
        let mut fb = Framebuffer::new(2, 1);
        fb.set_pixel(5, 0, Rgb::new(1, 2, 3));
        fb.set_pixel(0, 9, Rgb::new(1, 2, 3));
        let frame = present(&mut fb, ColorMode::Truecolor);
        assert!(!frame.contains("38;2;1;2;3"), "{frame:?}");
    }
}
