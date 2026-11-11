//! Command-line interface.
//!
//! Milestone 1 exposes only `--help` and `--version`. Density, speed, and the
//! other flags arrive with the world they configure.

use clap::Parser;

/// Flying toasters in the terminal.
#[derive(Debug, Parser)]
#[command(name = "flying-toasters", version, about)]
pub struct Config {}

impl Config {
    pub fn from_args() -> Self {
        Self::parse()
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn empty_args_parse() {
        Config::try_parse_from(["flying-toasters"]).expect("no flags should parse");
    }

    #[test]
    fn later_milestone_flags_are_not_accepted_yet() {
        let err = Config::try_parse_from(["flying-toasters", "--toasters", "6"]);
        assert!(err.is_err());
    }

    #[test]
    fn version_matches_package() {
        assert_eq!(
            Config::command().get_version(),
            Some(env!("CARGO_PKG_VERSION"))
        );
    }
}
