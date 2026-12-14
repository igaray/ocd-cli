//! Command-line arguments of `ocd mrn`.

use crate::ocd::options::Mode;
use crate::ocd::options::Speaker;
use crate::ocd::options::Verbosity;
use clap::Args;
use std::path::PathBuf;

/// Arguments to the Mass Re-Name
#[derive(Clone, Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is an independent command-line flag"
)]
#[command(args_conflicts_with_subcommands = true)]
pub struct MassRenameArgs {
    #[arg(action = clap::ArgAction::Count)]
    #[arg(help = r#"Sets the verbosity level.
Default is low, one medium, two high, three or more debug."#)]
    #[arg(short = 'v')]
    pub(super) verbosity: u8,

    #[arg(help = "Silences all output.")]
    #[arg(long)]
    pub(super) silent: bool,

    #[arg(default_value = "./")]
    #[arg(help = "Run inside a given directory.")]
    #[arg(long)]
    #[arg(short = 'd')]
    pub(super) dir: PathBuf,

    #[arg(help = "Do not effect any changes on the filesystem.")]
    #[arg(long = "dry-run")]
    pub(super) dry_run: bool,

    #[arg(help = "Create undo script.")]
    #[arg(long)]
    #[arg(short = 'u')]
    pub(super) undo: bool,

    #[arg(help = "Do not ask for confirmation.")]
    #[arg(long)]
    pub(super) yes: bool,

    #[arg(help = "Rename files by calling `git mv`")]
    #[arg(long)]
    pub(super) git: bool,

    #[arg(default_value = "files")]
    #[arg(help = "Specified whether the rules are applied to directories, files or all.")]
    #[arg(short = 'm')]
    #[arg(long)]
    pub(super) mode: Mode,

    #[arg(help = "Recurse directories.")]
    #[arg(long)]
    #[arg(short = 'r')]
    pub(super) recurse: bool,

    #[arg(help = r#"The rewrite rules to apply to filenames.
The value is a comma-separated list of the following rules:
s                    Sanitize
cl                   Lower case
cu                   Upper case
ct                   Title case
cs                   Sentence case
jc                   Join camel case
jk                   Join kebab case
js                   Join snake case
sc                   Split camel case
sk                   Split kebab case
ss                   Split snake case
r <match> <text>     Replace <match> with <text>
                     <match> and <text> are both single-quote delimited strings
rdp                  Replace dashes with periods
rds                  Replace dashes with spaces
rdu                  Replace dashes with underscores
rpd                  Replace periods with dashes
rps                  Replace periods with spaces
rpu                  Replace periods with underscores
rsd                  Replace spaces with dashes
rsp                  Replace spaces with periods
rsu                  Replace spaces with underscores
rud                  Replace underscores with dashes
rup                  Replace underscores with periods
rus                  Replace underscores with spaces
i <pos> <text>       Insert <text> before the character at <pos>
                     <text> is a single-quote delimited string
                     <pos> may be a non-negative integer or the keyword 'end'
d <index> <pos>      Delete from <index> up to, not including, <pos>
                     <index> is a non-negative integer,
                     <pos> may be a non-negative integer or the keyword 'end'
                     Positions count characters from 0. One past the end of
                     a name is the end of that name.
em <extension>       Change the extension, or add it if the file has none.
                     <extension> is a single-quote delimited string
er                   Remove the extension.
o                    Interactive reorder, see documentation on use.
p <match> <replace>  Pattern match, see documentation on use."#)]
    pub(super) input: String,

    #[arg(
        help = r#"Operate only on files matching the glob pattern, e.g. `-g \"*.mp3\"`.
If --dir is specified as well it will be concatenated with the glob pattern.
If --recurse is also specified it will be ignored."#
    )]
    pub(super) glob: Option<String>,
}

impl Speaker for MassRenameArgs {
    fn verbosity(&self) -> Verbosity {
        crate::ocd::options::Verbosity::new(self.silent, self.verbosity)
    }
}
