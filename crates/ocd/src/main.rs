//! `ocd`: a command-line swiss army knife for working with files.
//!
//! This file holds only argument parsing and dispatch. Each subcommand lives in
//! its own module under `ocd`: `mrn` (mass rename), `tss` (time stamp sort) and
//! `pkb` (personal knowledge base utilities).

use crate::ocd::cli::Cli;
use crate::ocd::cli::OcdCommand;
use crate::ocd::pkb::PkbCommand;
use clap::Parser;
use std::error::Error;
use std::io;
use std::process::ExitCode;

mod ocd;

fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    match cli.command {
        OcdCommand::MassRename(args) => crate::ocd::mrn::run(&args)
            .map_err(|error| Box::<dyn Error>::from(io::Error::other(error.to_string()))),
        OcdCommand::TimeStampSort(args) => crate::ocd::tss::run(&args),
        OcdCommand::Pkb(args) => match args.command {
            PkbCommand::BookmarkCleaner(args) => crate::ocd::pkb::bmcleaner::run(&args),
            PkbCommand::Dlurl(args) => crate::ocd::pkb::dlurl::run(&args),
        },
        _ => Err("This subcommand has not been implemented yet".into()),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parses_pkb_bmcleaner_shape() {
        let cli = Cli::try_parse_from(["ocd", "pkb", "bmcleaner", "input.md"]).unwrap();
        let OcdCommand::Pkb(args) = cli.command else {
            panic!("expected pkb command");
        };
        let PkbCommand::BookmarkCleaner(args) = args.command else {
            panic!("expected bmcleaner command");
        };
        assert_eq!(args.input, PathBuf::from("input.md"));
        assert_eq!(args.output, PathBuf::from("output.md"));
        assert_eq!(args.log, PathBuf::from("bmcleaner.log"));
    }

    #[test]
    fn bmcleaner_requires_input() {
        assert!(Cli::try_parse_from(["ocd", "pkb", "bmcleaner"]).is_err());
    }

    #[test]
    fn fatal_errors_are_returned() {
        let cli = Cli::try_parse_from(["ocd", "pkb", "bmcleaner", "definitely-missing-input.md"])
            .unwrap();
        assert!(run(cli).is_err());
    }
}
