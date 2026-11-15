//! Flying toasters terminal screensaver.
//!
//! The frame loop diffs a half-block framebuffer. A flock flies from the
//! top-right toward the bottom-left. Far sprites are slower and dimmer.

mod cli;
mod color;
mod framebuffer;
mod sprite;
mod sprites;
mod terminal;
mod world;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use framebuffer::Framebuffer;
use world::World;

/// Fixed until `--fps` arrives in milestone 5.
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
    let mut world = World::with_entropy(cols, rows.saturating_mul(2));
    let started_at = Instant::now();
    let mut previous = started_at;
    loop {
        let now = Instant::now();
        world.step(now.saturating_duration_since(previous).as_secs_f32());
        previous = now;
        fb.clear();
        world.draw(&mut fb, now.saturating_duration_since(started_at));
        let frame = fb.present(mode);
        if !frame.is_empty() {
            let mut out = io::stdout().lock();
            out.write_all(frame.as_bytes())?;
            out.flush()?;
        }
        let remaining = FRAME_BUDGET.saturating_sub(now.elapsed());
        if terminal::poll_quit(remaining)? {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::ColorMode;
    use crate::world::Settings;

    fn flown() -> World {
        let mut world = World::new(
            Settings {
                seed: 11,
                ..Settings::default()
            },
            200,
            120,
        );
        for _ in 0..300 {
            world.step(0.05);
        }
        world
    }

    #[test]
    fn the_flock_paints_in_either_color_mode_without_a_full_clear() {
        let world = flown();
        let mut fb = Framebuffer::new(200, 60);
        world.draw(&mut fb, Duration::from_secs(2));
        let truecolor = fb.present(ColorMode::Truecolor).to_string();
        assert!(truecolor.contains("2;150;156;158"), "chrome");
        assert!(truecolor.contains("2;206;138;58"), "toast");
        assert!(!truecolor.contains("\u{1b}[2J"));

        world.draw(&mut fb, Duration::from_secs(2));
        assert!(
            fb.present(ColorMode::Ansi256).is_empty(),
            "an unchanged flock must not redraw"
        );
    }
}
