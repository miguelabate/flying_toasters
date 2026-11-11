//! Flying toasters terminal screensaver.
//!
//! Milestone 1 owns startup and shutdown: take over a terminal, wait until
//! the user quits, and always restore the original terminal state.

mod cli;
mod terminal;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use crossterm::event::{self, Event, KeyEventKind};

fn main() -> ExitCode {
    // clap exits on its own for `--help` and `--version`.
    let _config = cli::Config::from_args();

    if let Err(err) = run() {
        eprintln!("flying-toasters: {err}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn run() -> io::Result<()> {
    if !io::stdout().is_terminal() {
        return Err(io::Error::other("stdout is not a terminal"));
    }

    terminal::install_panic_hook();
    terminal::install_ctrlc_handler()?;

    let _guard = terminal::TerminalGuard::enter()?;
    wait_for_quit()
}

/// Block until the user presses a key. Releases, mouse, and resize are ignored.
fn wait_for_quit() -> io::Result<()> {
    loop {
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => return Ok(()),
            // Bracketed paste quits on the first byte; a whole paste event does too.
            Event::Paste(_) => return Ok(()),
            _ => {}
        }
    }
}
