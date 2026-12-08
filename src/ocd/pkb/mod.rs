//! Personal knowledge base utilities.

pub(crate) mod bmcleaner;

use clap::Args;
use clap::Subcommand;

#[derive(Clone, Debug, Args)]
pub(crate) struct PkbArgs {
    #[command(subcommand)]
    pub(crate) command: PkbCommand,
}

#[derive(Clone, Debug, Subcommand)]
pub(crate) enum PkbCommand {
    #[command(name = "bmcleaner", about = "Add titles to Markdown bookmark links")]
    BookmarkCleaner(bmcleaner::BookmarkCleanerArgs),
}
