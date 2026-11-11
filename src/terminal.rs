//! Terminal session lifecycle.
//!
//! [`TerminalGuard`] enters the alternate screen, raw mode, and a hidden
//! cursor. [`restore`] is the single idempotent exit path: `Drop`, the panic
//! hook, and the Ctrl-C handler all call it. Calling it twice is safe.

use std::io::{self, Write};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::queue;
use crossterm::style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen,
};

/// Explicit `#000000`. ANSI "black" follows the theme and is not this color.
const BLACK: Color = Color::Rgb { r: 0, g: 0, b: 0 };

/// Set while the terminal is in the session state that [`restore`] undoes.
///
/// The flag, not a refcount, is the idempotency gate. The panic hook runs
/// before unwinding, so it and `Drop` both call [`restore`] on the same panic.
static SESSION_ACTIVE: AtomicBool = AtomicBool::new(false);

static PANIC_HOOK: Once = Once::new();

/// Restores the terminal exactly once per successful session entry.
///
/// Later calls are no-ops so a panic hook and a guard drop can both fire.
pub fn restore() {
    if !SESSION_ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }
    apply_terminal_restore();
}

fn apply_terminal_restore() {
    #[cfg(test)]
    if test_restore::suppressed() {
        test_restore::note_apply();
        return;
    }

    // Spec order: raw mode off, leave the alternate screen, show the cursor,
    // reset SGR, flush. Errors are ignored; a failed restore must not panic
    // from inside the panic hook.
    let _ = disable_raw_mode();
    let mut out = io::stdout().lock();
    let _ = queue_restore(&mut out);
    let _ = out.flush();
}

/// Leave the alternate screen, show the cursor, and reset SGR (`CSI 0 m`).
fn queue_restore(out: &mut impl Write) -> io::Result<()> {
    queue!(out, LeaveAlternateScreen, Show, ResetColor)?;
    Ok(())
}

/// Holds the terminal session. Dropping it calls [`restore`].
#[must_use = "dropping the guard restores the terminal immediately"]
pub struct TerminalGuard {
    _not_send: PhantomData<*const ()>,
}

impl TerminalGuard {
    /// Enter the alternate screen, enable raw mode, hide the cursor, and paint
    /// an explicit black frame.
    ///
    /// The guard is armed as soon as the terminal changes so a later error
    /// still restores it.
    pub fn enter() -> io::Result<Self> {
        let mut pending = Vec::new();
        // Buffer the mode switch so a failure to enter raw mode writes nothing.
        queue!(pending, EnterAlternateScreen)?;
        enable_raw_mode()?;

        SESSION_ACTIVE.store(true, Ordering::SeqCst);
        let guard = Self {
            _not_send: PhantomData,
        };
        if let Err(err) = finish_enter(&mut pending) {
            drop(guard);
            return Err(err);
        }
        Ok(guard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore();
    }
}

fn finish_enter(pending: &mut Vec<u8>) -> io::Result<()> {
    queue_hidden_black_frame(pending)?;
    let mut out = io::stdout().lock();
    out.write_all(pending)?;
    out.flush()?;
    Ok(())
}

/// Hide the cursor and paint `#000000` without assuming the theme background.
///
/// `CSI 0 m` is intentionally absent. A reset here would reveal the theme.
fn queue_hidden_black_frame(out: &mut impl Write) -> io::Result<()> {
    // The frame is an image. crossterm would otherwise drop these SGR
    // sequences when NO_COLOR is set, and the theme background would show.
    crossterm::style::force_color_output(true);
    queue!(
        out,
        Hide,
        SetBackgroundColor(BLACK),
        SetForegroundColor(BLACK),
        Clear(ClearType::All),
        MoveTo(0, 0),
    )?;
    Ok(())
}

/// Wait until `timeout` elapses or the user quits.
///
/// Returns `true` when a key press (including Ctrl-C as a byte) or a paste
/// should end the session. Resize and key-release events are ignored, and the
/// wait is `event::poll`, so an idle frame sleeps instead of spinning.
pub fn poll_quit(timeout: Duration) -> io::Result<bool> {
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        if now >= deadline {
            return Ok(false);
        }
        if event::poll(deadline.saturating_duration_since(now))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => return Ok(true),
                Event::Paste(_) => return Ok(true),
                _ => {}
            }
        } else {
            return Ok(false);
        }
    }
}

/// Install a panic hook that restores the terminal before the default printer.
///
/// The hook runs before unwinding, so it covers a panic outside the guard.
/// `Drop` still calls [`restore`] during unwind; the second call is a no-op.
pub fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore();
            previous(info);
        }));
    });
}

/// Restore and exit when Ctrl-C arrives as a signal rather than a key.
///
/// Raw mode delivers Ctrl-C as the byte `0x03`, which the main loop treats as
/// a key. This handler covers a real `SIGINT` (and, on Windows, a console
/// control event), which does not arrive as input.
pub fn install_ctrlc_handler() -> io::Result<()> {
    #[cfg(unix)]
    {
        install_unix_sigint_handler()
    }
    #[cfg(windows)]
    {
        install_windows_ctrl_handler()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(())
    }
}

#[cfg(unix)]
fn install_unix_sigint_handler() -> io::Result<()> {
    use std::sync::atomic::AtomicI32;
    use std::thread;

    static WRITE_FD: AtomicI32 = AtomicI32::new(-1);

    // The handler only writes one byte. A normal thread calls `restore`,
    // because termios and `process::exit` are not safe inside the handler.
    let mut fds = [0; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let read_fd = fds[0];
    let write_fd = fds[1];

    if let Err(err) = set_cloexec_and_nonblock(read_fd, write_fd) {
        unsafe {
            libc::close(read_fd);
            libc::close(write_fd);
        }
        return Err(err);
    }

    WRITE_FD.store(write_fd, Ordering::SeqCst);

    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = handle_sigint as *const () as libc::sighandler_t;
        action.sa_flags = libc::SA_RESTART;
        if libc::sigemptyset(&mut action.sa_mask) != 0
            || libc::sigaction(libc::SIGINT, &action, std::ptr::null_mut()) != 0
        {
            let err = io::Error::last_os_error();
            WRITE_FD.store(-1, Ordering::SeqCst);
            libc::close(read_fd);
            libc::close(write_fd);
            return Err(err);
        }
    }

    extern "C" fn handle_sigint(_signum: libc::c_int) {
        let fd = WRITE_FD.load(Ordering::SeqCst);
        if fd < 0 {
            return;
        }
        let byte = [1u8];
        unsafe {
            libc::write(fd, byte.as_ptr().cast(), 1);
        }
    }

    thread::Builder::new()
        .name("sigint-restore".into())
        .spawn(move || {
            let mut byte = [0u8; 1];
            loop {
                let n = unsafe { libc::read(read_fd, byte.as_mut_ptr().cast(), 1) };
                if n >= 0 {
                    break;
                }
                if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    break;
                }
            }
            restore();
            std::process::exit(130);
        })
        .map(|_| ())?;

    Ok(())
}

#[cfg(unix)]
fn set_cloexec_and_nonblock(read_fd: libc::c_int, write_fd: libc::c_int) -> io::Result<()> {
    for fd in [read_fd, write_fd] {
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    let flags = unsafe { libc::fcntl(write_fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(write_fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn install_windows_ctrl_handler() -> io::Result<()> {
    unsafe extern "system" fn handler(ctrl_type: u32) -> i32 {
        const CTRL_C_EVENT: u32 = 0;
        const CTRL_BREAK_EVENT: u32 = 1;
        if ctrl_type == CTRL_C_EVENT || ctrl_type == CTRL_BREAK_EVENT {
            restore();
            std::process::exit(130);
        }
        0
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    if unsafe { SetConsoleCtrlHandler(Some(handler), 1) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod test_restore {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    thread_local! {
        // `const { ... }` would satisfy newer clippy, but that syntax needs Rust 1.79.
        // The inner allow is unknown to the 1.74 clippy, so unknown_lints stays too.
        #[allow(unknown_lints)]
        #[allow(clippy::missing_const_for_thread_local)]
        static SUPPRESS: Cell<bool> = Cell::new(false);
    }

    static APPLY_COUNT: AtomicUsize = AtomicUsize::new(0);

    pub fn suppressed() -> bool {
        SUPPRESS.with(Cell::get)
    }

    pub fn note_apply() {
        APPLY_COUNT.fetch_add(1, Ordering::SeqCst);
    }

    pub fn set_suppress(value: bool) {
        SUPPRESS.with(|cell| cell.set(value));
    }

    pub fn reset_count() {
        APPLY_COUNT.store(0, Ordering::SeqCst);
    }

    pub fn count() -> usize {
        APPLY_COUNT.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use std::marker::PhantomData;
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    use super::test_restore;
    use super::{
        queue_hidden_black_frame, queue_restore, restore, EnterAlternateScreen, TerminalGuard,
        SESSION_ACTIVE,
    };
    use crossterm::queue;

    /// Session flag and apply counter are process-global; keep these serialized.
    fn with_session(test: impl FnOnce()) {
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|err| err.into_inner());
        test_restore::set_suppress(true);
        test_restore::reset_count();
        SESSION_ACTIVE.store(false, Ordering::SeqCst);
        test();
        SESSION_ACTIVE.store(false, Ordering::SeqCst);
    }

    #[test]
    fn restore_is_safe_to_call_twice() {
        with_session(|| {
            // No session: neither call touches the terminal.
            restore();
            restore();
            assert_eq!(test_restore::count(), 0);

            SESSION_ACTIVE.store(true, Ordering::SeqCst);
            restore();
            restore();
            assert_eq!(test_restore::count(), 1);
            assert!(!SESSION_ACTIVE.load(Ordering::SeqCst));
        });
    }

    #[test]
    fn guard_drop_then_restore_applies_once() {
        with_session(|| {
            SESSION_ACTIVE.store(true, Ordering::SeqCst);
            {
                let _guard = TerminalGuard {
                    _not_send: PhantomData,
                };
            }
            assert_eq!(test_restore::count(), 1);
            assert!(!SESSION_ACTIVE.load(Ordering::SeqCst));

            // The panic hook calls restore again after Drop. Still one apply.
            restore();
            assert_eq!(test_restore::count(), 1);
        });
    }

    #[test]
    fn restore_sequence_resets_the_terminal() {
        let mut buf = Vec::new();
        queue_restore(&mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        let leave = text.find("\u{1b}[?1049l").expect("leave alternate screen");
        let show = text.find("\u{1b}[?25h").expect("show cursor");
        let reset = text.find("\u{1b}[0m").expect("reset SGR");
        assert!(leave < show && show < reset, "{text:?}");
        assert!(
            !text.contains("\u{1b}[2J"),
            "restore must not clear the screen"
        );
    }

    #[test]
    fn enter_sequence_hides_cursor_and_paints_explicit_black() {
        let mut buf = Vec::new();
        queue!(buf, EnterAlternateScreen).unwrap();
        queue_hidden_black_frame(&mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();

        let enter = text.find("\u{1b}[?1049h").expect("alternate screen");
        let hide = text.find("\u{1b}[?25l").expect("hide cursor");
        let background = text.find("\u{1b}[48;2;0;0;0m").expect("black background");
        let clear = text.find("\u{1b}[2J").expect("clear");
        assert!(
            enter < hide && hide < background && background < clear,
            "{text:?}"
        );
        assert!(
            !text.contains("\u{1b}[0m"),
            "the frame must not reset SGR: {text:?}"
        );
    }
}
