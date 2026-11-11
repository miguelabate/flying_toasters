//! Flying toasters terminal screensaver.
//!
//! The frame loop diffs a half-block framebuffer. A moving pixel stands in
//! for sprites until milestone 3.

mod cli;
mod color;
mod framebuffer;
mod terminal;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use color::Rgb;
use framebuffer::Framebuffer;

/// Placeholder motion. Milestone 5 replaces this with `--fps`.
const FRAME_BUDGET: Duration = Duration::from_nanos(1_000_000_000 / 30);

fn main() -> ExitCode {
    // clap exits on its own for `--help` and `--version`.
    let config = cli::Config::from_args();

    if let Err(err) = run(&config) {
        eprintln!("flying-toasters: {err}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn run(config: &cli::Config) -> io::Result<()> {
    if !io::stdout().is_terminal() {
        return Err(io::Error::other("stdout is not a terminal"));
    }

    terminal::install_panic_hook();
    terminal::install_ctrlc_handler()?;

    let _guard = terminal::TerminalGuard::enter()?;
    let (cols, rows) = crossterm::terminal::size()?;
    if cols == 0 || rows == 0 {
        return Err(io::Error::other("terminal size is zero"));
    }

    let mode = config.color_mode();
    let mut fb = Framebuffer::new(cols, rows);
    let mut frame_index: u64 = 0;
    loop {
        let started = Instant::now();
        fb.clear();
        draw_test_pixel(&mut fb, frame_index);
        let frame = fb.present(mode);
        if !frame.is_empty() {
            let mut out = io::stdout().lock();
            out.write_all(frame.as_bytes())?;
            out.flush()?;
        }
        frame_index = frame_index.wrapping_add(1);
        let remaining = FRAME_BUDGET.saturating_sub(started.elapsed());
        if terminal::poll_quit(remaining)? {
            break;
        }
    }
    Ok(())
}

/// One bright pixel walking in row-major order. Milestone 3 deletes this.
fn draw_test_pixel(fb: &mut Framebuffer, frame: u64) {
    let cols = u64::from(fb.cols());
    let pixel_rows = u64::from(fb.pixel_rows());
    if cols == 0 || pixel_rows == 0 {
        return;
    }
    let x = (frame % cols) as u16;
    let y = ((frame / cols) % pixel_rows) as u16;
    fb.set_pixel(x, y, Rgb::new(255, 176, 32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::ColorMode;

    fn half_blocks(frame: &str) -> usize {
        frame.chars().filter(|ch| *ch == '\u{2580}').count()
    }

    #[test]
    fn test_pixel_second_frame_is_a_small_diff() {
        let mut fb = Framebuffer::new(8, 3);
        fb.clear();
        draw_test_pixel(&mut fb, 0);
        let first = fb.present(ColorMode::Truecolor).to_string();
        fb.clear();
        draw_test_pixel(&mut fb, 1);
        let second = fb.present(ColorMode::Truecolor).to_string();

        assert!(half_blocks(&first) > 8, "{first:?}");
        assert!(half_blocks(&second) <= 4, "{second:?}");
        assert!(second.contains('\u{2580}'), "{second:?}");
        assert!(!second.contains("\u{1b}[2J"), "{second:?}");
        assert!(!second.contains("\u{1b}[0m"), "{second:?}");
    }
}
