//! Process-level CLI contract: help text and clap's exit codes.

use std::process::Command;

/// `cargo test` sets this. `cargo clippy` compiles integration tests without it.
fn flying_toasters_bin() -> &'static str {
    option_env!("CARGO_BIN_EXE_flying_toasters").unwrap_or(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/target/debug/flying-toasters"
    ))
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(flying_toasters_bin())
        .args(args)
        .output()
        .expect("spawn flying-toasters")
}

#[test]
fn help_documents_quit_no_color_and_auto_fallback() {
    let output = run(&["--help"]);
    assert!(output.status.success(), "stderr: {:?}", output.stderr);
    let help = String::from_utf8_lossy(&output.stdout);
    for needle in [
        "any key",
        "Ctrl-C",
        "NO_COLOR",
        "256 colors",
        "COLORTERM",
        "truecolor",
    ] {
        assert!(help.contains(needle), "help missing {needle:?}:\n{help}");
    }
}

#[test]
fn out_of_range_values_exit_with_code_two() {
    let cases: &[&[&str]] = &[
        &["--toasters", "0"],
        &["--toasters", "65"],
        &["--speed=0"],
        &["--speed=-1"],
        &["--speed=10.1"],
        &["--speed=nan"],
        &["--fps", "0"],
        &["--fps", "61"],
        &["--toast-ratio=-0.1"],
        &["--toast-ratio", "1.5"],
    ];
    for args in cases {
        let output = run(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?} should exit 2; stderr: {stderr}"
        );
        assert!(output.stdout.is_empty(), "args {args:?}");
        assert!(!stderr.is_empty(), "args {args:?}");
    }
}

#[test]
fn boundary_values_are_accepted() {
    // A valid config reaches the tty check, which exits 1 on a pipe.
    let cases: &[&[&str]] = &[
        &["--toasters", "1", "--speed", "0.1", "--fps", "1"],
        &[
            "--toasters",
            "64",
            "--speed",
            "10",
            "--fps",
            "60",
            "--toast-ratio",
            "1",
            "--seed",
            "0",
        ],
        &["--toast-ratio", "0", "--color", "ansi256"],
    ];
    for args in cases {
        let output = run(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(1),
            "args {args:?} should pass clap; stderr: {stderr}"
        );
        assert!(stderr.contains("stdout is not a terminal"), "{stderr}");
    }
}
