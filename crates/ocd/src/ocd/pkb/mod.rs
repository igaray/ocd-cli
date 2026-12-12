//! Personal knowledge base utilities.

pub mod bmcleaner;
pub mod dlurl;

use clap::Args;
use clap::Subcommand;

#[derive(Clone, Debug, Args)]
pub struct PkbArgs {
    #[command(subcommand)]
    pub(crate) command: PkbCommand,
}

#[derive(Clone, Debug, Subcommand)]
pub enum PkbCommand {
    #[command(name = "bmcleaner", about = "Add titles to Markdown bookmark links")]
    BookmarkCleaner(bmcleaner::BookmarkCleanerArgs),
    #[command(
        name = "dlurl",
        about = "Download a webpage as markdown with local images"
    )]
    Dlurl(dlurl::DlurlArgs),
}
