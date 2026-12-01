//! Flying toasters terminal screensaver.
//!
//! The frame loop diffs a braille-dot framebuffer. A flock flies from the
//! top-right toward the bottom-left. Far sprites are slower and dimmer.
//! Resize rebuilds the buffers and full-paints. Below the minimum size the
//! simulation pauses. The loop sleeps in `event::poll`.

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
use terminal::SessionEvent;
use world::World;

fn main() -> ExitCode {
    // clap exits on its own for `--help`, `--version`, and invalid values.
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

    let mode = config.color_mode();
    let frame_budget = config.frame_budget();
    let mut fb = Framebuffer::new(cols, rows);
    let mut world = World::from_config(config, fb.pixel_cols(), fb.pixel_rows());
    // A flock spawned on a too-small screen must not be kept when the window
    // grows: those entry edges would sit in the interior.
    let mut placed = !terminal::is_too_small(cols, rows);
    if !placed {
        paint_too_small(&mut fb, mode)?;
    }

    let started_at = Instant::now();
    let mut previous = started_at;
    // Zero so the first frame is not delayed. Later deadlines are a full budget.
    let mut deadline = started_at;

    loop {
        // Idle time sleeps inside `event::poll`. A zero timeout is one poll, not a spin.
        let timeout = deadline.saturating_duration_since(Instant::now());
        match terminal::poll_session(timeout)? {
            SessionEvent::Quit => break,
            SessionEvent::Resize(new_cols, new_rows) => {
                fb.resize(new_cols, new_rows);
                if terminal::is_too_small(new_cols, new_rows) {
                    paint_too_small(&mut fb, mode)?;
                    previous = Instant::now();
                    deadline = Instant::now() + frame_budget;
                    continue;
                }
                layout_flock(&mut world, &fb, &mut placed);
                previous = Instant::now();
            }
            SessionEvent::Timeout if terminal::is_too_small(fb.cols(), fb.rows()) => {
                deadline = Instant::now() + frame_budget;
                continue;
            }
            SessionEvent::Timeout => {}
        }

        let now = Instant::now();
        world.step(now.saturating_duration_since(previous).as_secs_f32());
        previous = now;
        paint(
            &mut fb,
            &world,
            mode,
            now.saturating_duration_since(started_at),
        )?;
        deadline = now + frame_budget;
    }
    Ok(())
}

fn layout_flock(world: &mut World, fb: &Framebuffer, placed: &mut bool) {
    let width = fb.pixel_cols();
    let height = fb.pixel_rows();
    if !*placed {
        world.respawn_all(width, height);
        *placed = true;
    } else if !world.screen_is(width, height) {
        world.resize(width, height);
    }
}

fn paint(
    fb: &mut Framebuffer,
    world: &World,
    mode: color::ColorMode,
    elapsed: Duration,
) -> io::Result<()> {
    fb.clear();
    world.draw(fb, elapsed);
    write_stdout(fb.present(mode))
}

fn paint_too_small(fb: &mut Framebuffer, mode: color::ColorMode) -> io::Result<()> {
    let cols = fb.cols();
    let rows = fb.rows();
    let buf = fb.output_buf();
    terminal::write_too_small(buf, cols, rows, mode);
    write_stdout(buf)
}

fn write_stdout(frame: &str) -> io::Result<()> {
    if frame.is_empty() {
        return Ok(());
    }
    let mut out = io::stdout().lock();
    out.write_all(frame.as_bytes())?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clap::Parser;

    use super::*;
    use crate::color::ColorMode;

    fn flown() -> World {
        let config = cli::Config::try_parse_from(["flying-toasters", "--seed", "11"])
            .expect("test config parses");
        let mut world = World::from_config(&config, 200, 120);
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
