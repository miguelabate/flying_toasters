//! Command-line interface.
//!
//! The defaults and ranges here are the single source of truth for the
//! world's tuning knobs. Values outside a range are clap errors (exit 2).

use std::time::Duration;

use clap::{Parser, ValueEnum};

use crate::color::{self, ColorMode};

const DEFAULT_TOASTERS: usize = 6;
const DEFAULT_SPEED: f32 = 1.0;
const DEFAULT_FPS: u16 = 30;
const DEFAULT_TOAST_RATIO: f32 = 0.33;

const MIN_TOASTERS: usize = 1;
const MAX_TOASTERS: usize = 64;
const MIN_SPEED: f32 = 0.1;
const MAX_SPEED: f32 = 10.0;
const MIN_FPS: u16 = 1;
const MAX_FPS: u16 = 60;
const MIN_TOAST_RATIO: f32 = 0.0;
const MAX_TOAST_RATIO: f32 = 1.0;

/// Flying toasters in the terminal.
#[derive(Debug, Parser)]
#[command(
    name = "flying-toasters",
    version,
    about,
    after_help = "Quit with any key or Ctrl-C.\n\n\
NO_COLOR is ignored: the screen is an image, not text.\n\n\
--color auto falls back to 256 colors unless COLORTERM indicates truecolor\n\
(contains \"truecolor\" or \"24bit\"). Use --color truecolor to force truecolor."
)]
pub struct Config {
    /// Total flying objects (toasters plus toast).
    #[arg(
        short = 'n',
        long,
        value_parser = parse_toasters,
        default_value_t = DEFAULT_TOASTERS
    )]
    toasters: usize,

    /// Multiplies every layer velocity.
    #[arg(
        short = 's',
        long,
        value_parser = parse_speed,
        default_value_t = DEFAULT_SPEED
    )]
    speed: f32,

    /// Target frame rate.
    #[arg(
        short = 'f',
        long,
        value_parser = parse_fps,
        default_value_t = DEFAULT_FPS
    )]
    fps: u16,

    /// Fraction of objects that are toast.
    #[arg(
        short = 't',
        long,
        value_parser = parse_toast_ratio,
        default_value_t = DEFAULT_TOAST_RATIO
    )]
    toast_ratio: f32,

    /// `auto` follows COLORTERM (truecolor or 24bit, otherwise 256 colors). `truecolor` forces it.
    #[arg(short = 'c', long, value_enum, default_value_t = ColorArg::Auto)]
    color: ColorArg,

    /// RNG seed. Omit to draw entropy.
    #[arg(long)]
    seed: Option<u64>,
}

/// `--color` values. `auto` is the spec default.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum ColorArg {
    /// Truecolor when COLORTERM contains truecolor or 24bit; otherwise 256 colors.
    #[default]
    Auto,
    /// Force truecolor SGR.
    Truecolor,
    /// Force the 256-color cube and gray ramp.
    Ansi256,
}

impl ColorArg {
    pub fn resolve(self, colorterm: Option<&str>) -> ColorMode {
        match self {
            Self::Auto => color::detect_color_mode(colorterm),
            Self::Truecolor => ColorMode::Truecolor,
            Self::Ansi256 => ColorMode::Ansi256,
        }
    }
}

impl Config {
    pub fn from_args() -> Self {
        Self::parse()
    }

    pub fn color_mode(&self) -> ColorMode {
        self.color
            .resolve(std::env::var("COLORTERM").ok().as_deref())
    }

    pub fn frame_budget(&self) -> Duration {
        Duration::from_nanos(1_000_000_000 / u64::from(self.fps))
    }

    pub fn toasters(&self) -> usize {
        self.toasters
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn toast_ratio(&self) -> f32 {
        self.toast_ratio
    }

    /// The explicit seed, or entropy when `--seed` is absent.
    pub fn resolved_seed(&self) -> u64 {
        self.seed.unwrap_or_else(rand::random)
    }
}

fn parse_toasters(raw: &str) -> Result<usize, String> {
    let value = raw
        .parse::<usize>()
        .map_err(|_| format!("`{raw}` is not a whole number"))?;
    if (MIN_TOASTERS..=MAX_TOASTERS).contains(&value) {
        Ok(value)
    } else {
        Err(format!("must be between {MIN_TOASTERS} and {MAX_TOASTERS}"))
    }
}

fn parse_speed(raw: &str) -> Result<f32, String> {
    let value = raw
        .parse::<f32>()
        .map_err(|_| format!("`{raw}` is not a number"))?;
    if value.is_finite() && (MIN_SPEED..=MAX_SPEED).contains(&value) {
        Ok(value)
    } else {
        Err(format!("must be between {MIN_SPEED} and {MAX_SPEED}"))
    }
}

fn parse_fps(raw: &str) -> Result<u16, String> {
    let value = raw
        .parse::<u16>()
        .map_err(|_| format!("`{raw}` is not a whole number"))?;
    if (MIN_FPS..=MAX_FPS).contains(&value) {
        Ok(value)
    } else {
        Err(format!("must be between {MIN_FPS} and {MAX_FPS}"))
    }
}

fn parse_toast_ratio(raw: &str) -> Result<f32, String> {
    let value = raw
        .parse::<f32>()
        .map_err(|_| format!("`{raw}` is not a number"))?;
    if value.is_finite() && (MIN_TOAST_RATIO..=MAX_TOAST_RATIO).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "must be between {MIN_TOAST_RATIO} and {MAX_TOAST_RATIO}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, Parser};

    use super::*;
    use crate::color::ColorMode;

    fn parse(args: &[&str]) -> Config {
        let mut argv = vec!["flying-toasters"];
        argv.extend_from_slice(args);
        Config::try_parse_from(argv).expect("test args should parse")
    }

    #[test]
    fn empty_args_parse() {
        Config::try_parse_from(["flying-toasters"]).expect("no flags should parse");
    }

    #[test]
    fn defaults_match_the_spec() {
        let config = parse(&[]);
        assert_eq!(config.toasters(), 6);
        assert_eq!(config.speed(), 1.0);
        assert_eq!(config.fps, 30);
        assert_eq!(config.toast_ratio(), 0.33);
        assert_eq!(config.color, ColorArg::Auto);
        assert_eq!(config.seed, None);
        assert_eq!(
            config.frame_budget(),
            Duration::from_nanos(1_000_000_000 / 30)
        );
    }

    #[test]
    fn every_flag_parses() {
        let config = parse(&[
            "--toasters",
            "10",
            "--speed",
            "2.5",
            "--fps",
            "60",
            "--toast-ratio",
            "0.5",
            "--color",
            "truecolor",
            "--seed",
            "42",
        ]);
        assert_eq!(config.toasters(), 10);
        assert_eq!(config.speed(), 2.5);
        assert_eq!(config.fps, 60);
        assert_eq!(config.toast_ratio(), 0.5);
        assert_eq!(config.color, ColorArg::Truecolor);
        assert_eq!(config.resolved_seed(), 42);

        let short = parse(&[
            "-n", "3", "-s", "0.5", "-f", "15", "-t", "0", "-c", "ansi256",
        ]);
        assert_eq!(short.toasters(), 3);
        assert_eq!(short.speed(), 0.5);
        assert_eq!(short.fps, 15);
        assert_eq!(short.toast_ratio(), 0.0);
        assert_eq!(short.color, ColorArg::Ansi256);
    }

    #[test]
    fn boundary_values_parse() {
        let low = parse(&[
            "--toasters",
            "1",
            "--speed",
            "0.1",
            "--fps",
            "1",
            "--toast-ratio",
            "0",
            "--seed",
            "0",
        ]);
        assert_eq!(low.toasters(), 1);
        assert_eq!(low.speed(), 0.1);
        assert_eq!(low.fps, 1);
        assert_eq!(low.toast_ratio(), 0.0);

        let high = parse(&[
            "--toasters",
            "64",
            "--speed",
            "10",
            "--fps",
            "60",
            "--toast-ratio",
            "1",
            "--seed",
            "18446744073709551615",
        ]);
        assert_eq!(high.toasters(), 64);
        assert_eq!(high.speed(), 10.0);
        assert_eq!(high.fps, 60);
        assert_eq!(high.toast_ratio(), 1.0);
        assert_eq!(high.resolved_seed(), u64::MAX);
    }

    #[test]
    fn out_of_range_values_are_clap_errors_with_exit_two() {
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
            let err = Config::try_parse_from(
                std::iter::once("flying-toasters").chain(args.iter().copied()),
            )
            .unwrap_err();
            assert_eq!(err.exit_code(), 2, "{args:?}: {err}");
        }
    }

    #[test]
    fn seed_is_optional_and_explicit_seeds_are_stable() {
        let explicit = parse(&["--seed", "42"]);
        assert_eq!(explicit.seed, Some(42));
        assert_eq!(explicit.resolved_seed(), 42);
        assert_eq!(explicit.resolved_seed(), 42);

        let entropy = parse(&[]);
        assert_eq!(entropy.seed, None);
    }

    #[test]
    fn color_flag_resolves_auto_truecolor_and_ansi256() {
        let auto = Config::try_parse_from(["flying-toasters"]).unwrap();
        assert_eq!(auto.color, ColorArg::Auto);
        assert_eq!(auto.color.resolve(None), ColorMode::Ansi256);
        assert_eq!(auto.color.resolve(Some("truecolor")), ColorMode::Truecolor);
        assert_eq!(
            auto.color.resolve(Some("gnome-24bit")),
            ColorMode::Truecolor
        );
        assert_eq!(
            auto.color.resolve(Some("xterm-256color")),
            ColorMode::Ansi256
        );

        let forced = Config::try_parse_from(["flying-toasters", "--color", "truecolor"]).unwrap();
        assert_eq!(forced.color.resolve(None), ColorMode::Truecolor);
        let indexed = Config::try_parse_from(["flying-toasters", "-c", "ansi256"]).unwrap();
        assert_eq!(indexed.color.resolve(Some("truecolor")), ColorMode::Ansi256);
        assert!(Config::try_parse_from(["flying-toasters", "--color", "mono"]).is_err());
    }

    #[test]
    fn version_matches_package() {
        assert_eq!(
            Config::command().get_version(),
            Some(env!("CARGO_PKG_VERSION"))
        );
    }
}
