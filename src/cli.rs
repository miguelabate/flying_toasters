//! Command-line interface.
//!
//! Milestone 2 adds `--color`. Density, speed, and the other flags arrive
//! with the world they configure.

use clap::{Parser, ValueEnum};

use crate::color::{self, ColorMode};

/// Flying toasters in the terminal.
#[derive(Debug, Parser)]
#[command(name = "flying-toasters", version, about)]
pub struct Config {
    /// `auto` follows COLORTERM (truecolor or 24bit, otherwise 256 colors). `truecolor` forces it.
    #[arg(short = 'c', long, value_enum, default_value_t = ColorArg::Auto)]
    color: ColorArg,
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
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;
    use crate::color::ColorMode;

    #[test]
    fn empty_args_parse() {
        Config::try_parse_from(["flying-toasters"]).expect("no flags should parse");
    }

    #[test]
    fn later_milestone_flags_are_not_accepted_yet() {
        let err = Config::try_parse_from(["flying-toasters", "--toasters", "6"]);
        assert!(err.is_err());
        let err = Config::try_parse_from(["flying-toasters", "--fps", "30"]);
        assert!(err.is_err());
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
