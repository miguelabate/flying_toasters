//! Flying toasters terminal screensaver.
//!
//! The frame loop diffs a half-block framebuffer. A few stationary toasters
//! flap their wings, and one plain slice of toast sits with them, until
//! milestone 4 gives the flock real motion.

mod cli;
mod color;
mod framebuffer;
mod sprite;
mod sprites;
mod terminal;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use framebuffer::Framebuffer;
use sprite::{blit, wing_frame, WING_PERIOD};
use sprites::{PALETTE, TOAST, TOASTER};

/// Fixed until `--fps` arrives in milestone 5.
const FRAME_BUDGET: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// Fixed demo layout: fraction of the free space, and a wing-clock offset.
/// The sprites are 32px wide, so on an 80-column terminal the top pair sits
/// at the left and right edges and the third toaster drops to the bottom.
const TOASTER_LAYOUT: [(f32, f32, u64); 3] = [(0.0, 0.0, 0), (1.0, 0.0, 55), (0.28, 1.0, 110)];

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
    let clock = Instant::now();
    loop {
        let started = Instant::now();
        fb.clear();
        draw_demo(&mut fb, clock.elapsed());
        let frame = fb.present(mode);
        if !frame.is_empty() {
            let mut out = io::stdout().lock();
            out.write_all(frame.as_bytes())?;
            out.flush()?;
        }
        let remaining = FRAME_BUDGET.saturating_sub(started.elapsed());
        if terminal::poll_quit(remaining)? {
            break;
        }
    }
    Ok(())
}

/// Stationary toasters and one slice of toast. Wings use the wall clock.
fn draw_demo(fb: &mut Framebuffer, elapsed: Duration) {
    let screen_w = i32::from(fb.cols());
    let screen_h = i32::from(fb.pixel_rows());
    for (frac_x, frac_y, phase_ms) in TOASTER_LAYOUT {
        let frame = wing_frame(
            elapsed.saturating_add(Duration::from_millis(phase_ms)),
            WING_PERIOD,
        );
        let toaster = TOASTER[frame];
        let x = place(screen_w, i32::from(toaster.width), frac_x);
        let y = place(screen_h, i32::from(toaster.height), frac_y);
        blit(fb, toaster, x as f32, y as f32, &PALETTE);
    }
    let x = place(screen_w, i32::from(TOAST.width), 0.55);
    let y = place(screen_h, i32::from(TOAST.height), 0.42);
    blit(fb, &TOAST, x as f32, y as f32, &PALETTE);
}

fn place(screen: i32, sprite: i32, frac: f32) -> i32 {
    let room = screen - sprite;
    if room <= 0 {
        0
    } else {
        (frac * room as f32) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::ColorMode;

    fn half_blocks(frame: &str) -> usize {
        frame.chars().filter(|ch| *ch == '\u{2580}').count()
    }

    fn rendered(mode: ColorMode, elapsed: Duration) -> String {
        let mut fb = Framebuffer::new(80, 24);
        draw_demo(&mut fb, elapsed);
        fb.present(mode).to_string()
    }

    #[test]
    fn flap_dirties_wings_without_redrawing_the_screen() {
        let mut fb = Framebuffer::new(80, 24);
        draw_demo(&mut fb, Duration::ZERO);
        let first = fb.present(ColorMode::Truecolor).to_string();
        draw_demo(&mut fb, Duration::ZERO);
        assert!(fb.present(ColorMode::Truecolor).is_empty());

        draw_demo(&mut fb, Duration::from_millis(55));
        let second = fb.present(ColorMode::Truecolor).to_string();
        assert!(half_blocks(&second) > 0, "{second}");
        assert!(half_blocks(&second) < half_blocks(&first) / 2, "{second}");
        assert!(!second.contains("\u{1b}[2J"), "{second}");
        assert!(!second.contains("\u{1b}[0m"), "{second}");
    }

    #[test]
    fn demo_colors_match_the_mode() {
        let truecolor = rendered(ColorMode::Truecolor, Duration::ZERO);
        assert!(truecolor.contains("2;150;156;158"), "chrome");
        assert!(truecolor.contains("2;255;140;40"), "slot");
        assert!(truecolor.contains("2;92;86;48"), "olive side");
        assert!(truecolor.contains("2;206;138;58"), "toast");
        assert!(truecolor.contains("2;250;248;242"), "wing");

        let indexed = rendered(ColorMode::Ansi256, Duration::ZERO);
        assert!(indexed.contains("5;246"), "chrome ansi");
        assert!(indexed.contains("5;208"), "slot ansi");
        assert!(indexed.contains("5;58"), "olive ansi");
        assert!(indexed.contains("5;173"), "toast ansi");
        assert!(indexed.contains("5;255"), "wing ansi");
        assert!(!indexed.contains("38;2;"), "{indexed}");
    }
}
