//! The top-level command line: [`Cli`] and its subcommands.

use clap::Parser;
use clap::Subcommand;

/// The command line interface configuration.
#[derive(Debug, Parser)]
#[clap(name = "ocd")]
#[clap(author = "Iñaki Garay <igarai@gmail.com>")]
#[clap(version = env!("VERSION_STR") )] // set in build.rs
#[clap(about = "A swiss army knife of utilities to work with files.")]
#[clap(long_about = None)]
pub struct Cli {
    #[clap(subcommand)]
    pub command: OcdCommand,
}

/// All OCD commands.
#[derive(Clone, Debug, Subcommand)]
pub enum OcdCommand {
    #[clap(about = "Mass Re-Name")]
    #[clap(name = "mrn")]
    MassRename(crate::ocd::mrn::args::MassRenameArgs),

    #[clap(about = "Time Stamp Sort")]
    #[clap(name = "tss")]
    TimeStampSort(crate::ocd::tss::TimeStampSortArgs),

    #[clap(about = "Personal knowledge base utilities")]
    #[clap(name = "pkb")]
    Pkb(crate::ocd::pkb::PkbArgs),

    #[clap(about = "Fix ID3 tags")]
    #[clap(name = "id3")]
    FixID3 {},

    #[clap(about = "Run the Elephant client")]
    #[clap(name = "lphc")]
    ElephantClient {},

    #[clap(about = "Start the Elephant server")]
    #[clap(name = "lphs")]
    ElephantServer {},
}
