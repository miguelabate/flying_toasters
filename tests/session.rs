//! Process-level checks for startup and for a real pty session.
//!
//! Unit tests cover the restore gate without a tty. These tests spawn the
//! binary: once with a pipe (not a terminal) and once on a pseudo-terminal.

use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// `cargo test` sets this. `cargo clippy` compiles integration tests without it.
fn flying_toasters_bin() -> &'static str {
    option_env!("CARGO_BIN_EXE_flying_toasters").unwrap_or(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/target/debug/flying-toasters"
    ))
}

#[test]
fn stdout_not_a_tty_exits_with_one_stderr_line() {
    let output = Command::new(flying_toasters_bin())
        .output()
        .expect("spawn flying-toasters");

    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stdout.is_empty(),
        "stdout must be left untouched, got {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr utf-8");
    let lines: Vec<_> = stderr.lines().collect();
    assert_eq!(lines, ["flying-toasters: stdout is not a terminal"]);
}

#[test]
fn help_and_version_work_without_a_tty() {
    let exe = flying_toasters_bin();

    let help = Command::new(exe)
        .arg("--help")
        .output()
        .expect("spawn --help");
    assert!(help.status.success(), "stderr: {:?}", help.stderr);
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("flying-toasters"), "{help_text}");
    assert!(help_text.contains("--help"), "{help_text}");
    assert!(help_text.contains("--version"), "{help_text}");
    assert!(help.stderr.is_empty());

    let version = Command::new(exe)
        .arg("--version")
        .output()
        .expect("spawn --version");
    assert!(version.status.success());
    let version_text = String::from_utf8_lossy(&version.stdout);
    assert!(version_text.contains("flying-toasters"), "{version_text}");
    assert!(
        version_text.contains(env!("CARGO_PKG_VERSION")),
        "{version_text}"
    );
}

#[cfg(unix)]
mod pty {
    use super::*;
    use std::fs::File;
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::process::Child;
    use std::thread;

    struct Pty {
        master: File,
        slave_fd: libc::c_int,
        original: libc::termios,
    }

    impl Drop for Pty {
        fn drop(&mut self) {
            unsafe {
                libc::close(self.slave_fd);
            }
        }
    }

    impl Pty {
        fn open() -> Self {
            let mut master_fd = 0;
            let mut slave_fd = 0;
            let size = libc::winsize {
                ws_row: 24,
                ws_col: 80,
                ws_xpixel: 0,
                ws_ypixel: 0,
            };
            let rc = unsafe {
                libc::openpty(
                    &mut master_fd,
                    &mut slave_fd,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &size,
                )
            };
            assert_eq!(rc, 0, "openpty: {}", std::io::Error::last_os_error());

            let flags = unsafe { libc::fcntl(master_fd, libc::F_GETFL) };
            assert!(flags >= 0);
            assert_eq!(
                unsafe { libc::fcntl(master_fd, libc::F_SETFL, flags | libc::O_NONBLOCK) },
                0,
                "set master nonblocking"
            );

            let original = termios_of(slave_fd);
            let master = unsafe { File::from(OwnedFd::from_raw_fd(master_fd)) };
            Self {
                master,
                slave_fd,
                original,
            }
        }
    }

    fn termios_of(fd: libc::c_int) -> libc::termios {
        let mut termios = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::tcgetattr(fd, &mut termios) };
        assert_eq!(rc, 0, "tcgetattr: {}", std::io::Error::last_os_error());
        termios
    }

    fn spawn_on_pty(pty: &Pty) -> Child {
        spawn_session(pty, None, &[])
    }

    fn spawn_session(pty: &Pty, colorterm: Option<&str>, args: &[&str]) -> Child {
        let slave_fd = pty.slave_fd;
        let mut cmd = Command::new(flying_toasters_bin());
        cmd.args(args);
        if let Some(value) = colorterm {
            cmd.env("COLORTERM", value);
        }
        unsafe {
            cmd.pre_exec(move || {
                if libc::setsid() < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::ioctl(slave_fd, libc::TIOCSCTTY, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::dup2(slave_fd, libc::STDIN_FILENO) < 0
                    || libc::dup2(slave_fd, libc::STDOUT_FILENO) < 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        cmd.stderr(Stdio::piped())
            .spawn()
            .expect("spawn flying-toasters on pty")
    }

    fn read_available(master: &mut File, buf: &mut Vec<u8>) {
        let mut tmp = [0u8; 4096];
        loop {
            match master.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::Interrupted =>
                {
                    break;
                }
                Err(err) => panic!("read pty: {err}"),
            }
        }
    }

    /// Run the session until the child exits.
    ///
    /// `on_ready` fires once the black frame is visible, which is after raw
    /// mode is enabled (the frame is flushed only after that).
    fn run_session(
        pty: &mut Pty,
        on_ready: impl FnOnce(&mut Child, &mut File),
    ) -> (ExitStatus, Vec<u8>, String) {
        let mut child = spawn_on_pty(pty);
        let mut seen = Vec::new();
        let mut ready = false;
        let mut on_ready = Some(on_ready);
        let start = Instant::now();

        loop {
            if start.elapsed() > Duration::from_secs(5) {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "timed out waiting for the session to exit.\noutput: {:?}\nstderr: {}",
                    String::from_utf8_lossy(&seen),
                    read_stderr(&mut child)
                );
            }

            read_available(&mut pty.master, &mut seen);
            if !ready && session_is_up(&seen) {
                ready = true;
                let during = termios_of(pty.slave_fd);
                assert_eq!(
                    during.c_lflag & libc::ICANON,
                    0,
                    "raw mode should disable canonical input"
                );
                assert_eq!(
                    during.c_lflag & libc::ECHO,
                    0,
                    "raw mode should disable echo"
                );
                if let Some(on_ready) = on_ready.take() {
                    on_ready(&mut child, &mut pty.master);
                }
            }

            if let Some(status) = child.try_wait().expect("try_wait") {
                thread::sleep(Duration::from_millis(20));
                read_available(&mut pty.master, &mut seen);
                let stderr = read_stderr(&mut child);
                return (status, seen, stderr);
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn session_is_up(output: &[u8]) -> bool {
        let text = String::from_utf8_lossy(output);
        text.contains("\u{1b}[?1049h") && text.contains("\u{1b}[48;2;0;0;0m")
    }

    fn read_stderr(child: &mut Child) -> String {
        let Some(stderr) = child.stderr.as_mut() else {
            return String::new();
        };
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf);
        buf
    }

    fn assert_restored(output: &[u8]) {
        let text = String::from_utf8_lossy(output);
        let enter = text.find("\u{1b}[?1049h").expect("enter alt screen");
        let hide = text.find("\u{1b}[?25l").expect("hide cursor");
        let black = text.find("\u{1b}[48;2;0;0;0m").expect("explicit black");
        let leave = text.find("\u{1b}[?1049l").expect("leave alt screen");
        let show = text.find("\u{1b}[?25h").expect("show cursor");
        let reset = text.find("\u{1b}[0m").expect("reset SGR");
        assert!(enter < hide, "{text:?}");
        assert!(hide < black, "{text:?}");
        assert!(black < leave, "{text:?}");
        assert!(leave < show && show < reset, "{text:?}");
        assert!(
            !text.contains("\u{1b}[?1000h") && !text.contains("\u{1b}[?1003h"),
            "mouse capture must stay off: {text:?}"
        );
    }

    fn assert_termios_restored(pty: &Pty) {
        let after = termios_of(pty.slave_fd);
        assert_eq!(
            after.c_lflag, pty.original.c_lflag,
            "local termios flags were not restored"
        );
        assert_eq!(after.c_iflag, pty.original.c_iflag);
        assert_eq!(after.c_oflag, pty.original.c_oflag);
        assert_eq!(after.c_cflag, pty.original.c_cflag);
        assert_eq!(after.c_cc, pty.original.c_cc);
    }

    #[test]
    fn keypress_restores_the_terminal() {
        let mut pty = Pty::open();
        let (status, output, stderr) = run_session(&mut pty, |_child, master| {
            master.write_all(b"q").expect("write key");
            master.flush().expect("flush key");
        });
        assert!(
            status.success(),
            "status: {status:?}, stderr: {stderr}, output: {}",
            String::from_utf8_lossy(&output)
        );
        assert!(stderr.is_empty(), "{stderr}");
        assert_restored(&output);
        assert_termios_restored(&pty);
    }

    #[test]
    fn ctrl_c_byte_restores_the_terminal() {
        let mut pty = Pty::open();
        let (status, output, stderr) = run_session(&mut pty, |_child, master| {
            master.write_all(&[0x03]).expect("write ctrl-c");
            master.flush().expect("flush ctrl-c");
        });
        assert!(
            status.success(),
            "status: {status:?}, stderr: {stderr}, output: {}",
            String::from_utf8_lossy(&output)
        );
        assert_restored(&output);
        assert_termios_restored(&pty);
    }

    #[test]
    fn sigint_restores_the_terminal() {
        let mut pty = Pty::open();
        let (status, output, stderr) = run_session(&mut pty, |child, _master| {
            let rc = unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
            assert_eq!(rc, 0, "kill: {}", std::io::Error::last_os_error());
        });
        assert_eq!(
            status.code(),
            Some(130),
            "status: {status:?}, stderr: {stderr}, output: {}",
            String::from_utf8_lossy(&output)
        );
        assert_restored(&output);
        assert_termios_restored(&pty);
    }

    #[test]
    fn wing_flap_diffs_without_a_full_screen_clear() {
        let mut pty = Pty::open();
        // COLORTERM does not say truecolor; the flag forces it.
        let mut child = spawn_session(&pty, Some("dumb"), &["--color", "truecolor"]);
        let mut seen = Vec::new();
        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(3) {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "timed out waiting for two frames.\noutput: {}\nstderr: {}",
                    String::from_utf8_lossy(&seen),
                    read_stderr(&mut child)
                );
            }
            read_available(&mut pty.master, &mut seen);
            let text = String::from_utf8_lossy(&seen);
            if text.matches("\u{1b}[?2026l").count() >= 2 {
                break;
            }
            if child.try_wait().expect("try_wait").is_some() {
                panic!(
                    "exited before two frames.\noutput: {}\nstderr: {}",
                    String::from_utf8_lossy(&seen),
                    read_stderr(&mut child)
                );
            }
            thread::sleep(Duration::from_millis(10));
        }

        let text = String::from_utf8_lossy(&seen);
        let frames = sync_frames(&text);
        assert!(frames.len() >= 2, "{text:?}");
        let first_blocks = frames[0].chars().filter(|ch| *ch == '\u{2580}').count();
        let second_blocks = frames[1].chars().filter(|ch| *ch == '\u{2580}').count();
        assert!(
            first_blocks > 100,
            "first frame should paint the screen: {first_blocks}"
        );
        assert!(
            second_blocks > 0 && second_blocks < first_blocks / 2,
            "flap should be a partial diff, first {first_blocks} second {second_blocks}: {}",
            frames[1]
        );
        assert!(frames[0].contains("2;150;156;158"), "chrome: {}", frames[0]);
        assert!(frames[0].contains("2;255;140;40"), "slot: {}", frames[0]);
        assert!(frames[0].contains("2;206;138;58"), "toast: {}", frames[0]);
        assert!(
            frames[1].contains("2;250;248;242")
                || frames[1].contains("2;186;180;168")
                || frames[1].contains("2;132;126;116"),
            "{}",
            frames[1]
        );
        assert!(frames[1].contains("2;0;0;0"), "{}", frames[1]);
        assert!(!frames[0].contains("\u{1b}[2J"), "{}", frames[0]);
        assert!(!frames[1].contains("\u{1b}[2J"), "{}", frames[1]);
        assert!(!frames[0].contains("\u{1b}[0m"), "{}", frames[0]);
        assert_eq!(
            text.matches("\u{1b}[2J").count(),
            1,
            "startup clear is the only full-screen clear"
        );

        pty.master.write_all(b"q").expect("quit");
        pty.master.flush().expect("flush quit");
        let deadline = Instant::now() + Duration::from_secs(2);
        let status = loop {
            if let Some(status) = child.try_wait().expect("try_wait") {
                break status;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                panic!("did not exit after q");
            }
            read_available(&mut pty.master, &mut seen);
            thread::sleep(Duration::from_millis(10));
        };
        read_available(&mut pty.master, &mut seen);
        assert!(status.success(), "{status:?} {}", read_stderr(&mut child));
        assert_restored(&seen);
        assert_termios_restored(&pty);
    }

    #[test]
    fn ansi256_flag_overrides_truecolor_colorterm() {
        let mut pty = Pty::open();
        let mut child = spawn_session(&pty, Some("truecolor"), &["--color", "ansi256"]);
        let mut seen = Vec::new();
        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(3) {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "timed out waiting for a frame.\noutput: {}\nstderr: {}",
                    String::from_utf8_lossy(&seen),
                    read_stderr(&mut child)
                );
            }
            read_available(&mut pty.master, &mut seen);
            if String::from_utf8_lossy(&seen).contains("\u{1b}[?2026l") {
                break;
            }
            if child.try_wait().expect("try_wait").is_some() {
                panic!(
                    "exited before a frame.\noutput: {}\nstderr: {}",
                    String::from_utf8_lossy(&seen),
                    read_stderr(&mut child)
                );
            }
            thread::sleep(Duration::from_millis(10));
        }
        let text = String::from_utf8_lossy(&seen);
        let frames = sync_frames(&text);
        assert!(!frames.is_empty(), "{text}");
        assert!(frames[0].contains("5;246"), "chrome: {}", frames[0]);
        assert!(frames[0].contains("5;208"), "slot: {}", frames[0]);
        assert!(frames[0].contains("5;173"), "toast: {}", frames[0]);
        assert!(frames[0].contains("5;255"), "wing: {}", frames[0]);
        assert!(!frames[0].contains("38;2;"), "{}", frames[0]);

        pty.master.write_all(b"q").expect("quit");
        pty.master.flush().expect("flush quit");
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if child.try_wait().expect("try_wait").is_some() {
                break;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn sync_frames(text: &str) -> Vec<&str> {
        let mut frames = Vec::new();
        let mut rest = text;
        let begin = "\u{1b}[?2026h";
        let end = "\u{1b}[?2026l";
        while let Some(start) = rest.find(begin) {
            let after = &rest[start..];
            let Some(end_at) = after.find(end) else {
                break;
            };
            let close = end_at + end.len();
            frames.push(&after[..close]);
            rest = &after[close..];
        }
        frames
    }
}
