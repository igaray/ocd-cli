//! Command-line arguments of `ocd mrn`.

use crate::ocd::options::Mode;
use crate::ocd::options::Speaker;
use crate::ocd::options::Verbosity;
use clap::Args;

/// Arguments to the Mass Re-Name
#[derive(Clone, Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is an independent command-line flag"
)]
#[command(args_conflicts_with_subcommands = true)]
pub struct MassRenameArgs {
    #[command(flatten)]
    pub(super) ordering: crate::ocd::ordering::SortOptions,
    #[arg(action = clap::ArgAction::Count)]
    #[arg(help = crate::ocd::options::VERBOSITY_HELP)]
    #[arg(short = 'v')]
    pub(super) verbosity: u8,

    #[arg(help = crate::ocd::options::SILENT_HELP)]
    #[arg(long)]
    pub(super) silent: bool,

    #[command(flatten)]
    pub(super) traversal: crate::ocd::selection::Traversal,

    #[arg(help = "Preview the plan without changing the filesystem.")]
    #[arg(long = "dry-run")]
    pub(super) dry_run: bool,

    #[arg(help = "Create undo script.")]
    #[arg(long)]
    #[arg(short = 'u')]
    pub(super) undo: bool,

    #[arg(help = "Do not ask for confirmation.")]
    #[arg(long)]
    pub(super) yes: bool,

    #[arg(
        long,
        help = "Run without the TUI or reorder prompts. Use --yes to skip confirmation."
    )]
    pub(super) noui: bool,

    /// Run without the TUI, allowing interactive reorder (o).
    #[arg(long, conflicts_with = "noui")]
    pub(super) batch: bool,

    #[arg(help = "Rename files by calling `git mv`")]
    #[arg(long)]
    pub(super) git: bool,

    #[arg(default_value = "files")]
    #[arg(help = "Specify whether the rules are applied to directories, files or all.")]
    #[arg(short = 'm')]
    #[arg(long)]
    pub(super) mode: Mode,

    /// Select files by original final extension (files mode only). Repeat or
    /// separate with commas. One leading dot is optional; ASCII case is ignored.
    #[arg(long,value_delimiter=',',value_parser=crate::ocd::selection::parse_extension)]
    pub(super) extensions: Vec<String>,

    #[arg(help = r#"The rewrite rules to apply to filenames.
The value is a comma-separated list of the following rules:
s [case [separator]] Sanitize without arguments; case alone preserves separators
                     Case: l lower, u upper, i invert, t title, s sentence, c camel
                     Split words and join: n none, s space, p period, u underscore, d dash
r <from> <to>        Replace all occurrences of <from> with <to>
                     Each operand: 'text', d (dash), p (period), s (space), u (underscore)
i <pos> <text>       Insert <text> before the character at <pos>
                     <text> is a single-quote delimited string
                     <pos> may be a non-negative integer or the unquoted keyword end
d <index> <pos>      Delete from <index> up to, not including, <pos>
                     <index> is a non-negative integer,
                     <pos> may be a non-negative integer or the unquoted keyword end
                     Positions count characters from 0. One past the end of
                     a name is the end of that name.
em <extension>       Change the extension, or add it if the file has none.
                     <extension> is a single-quote delimited string
er                   Remove the extension.
tss [src [src [src]]] Set the date folder (files only). Try distinct sources in order:
                     p path, e EXIF, f filesystem. Default: p e f.
o                    Interactive reorder (requires --batch).
p <match> <replace>  Pattern match, see documentation on use."#)]
    #[arg(required_if_eq_any = [("noui", "true"), ("batch", "true")])]
    pub(super) input: Option<String>,

    #[arg(
        help = r#"Optional positional glob, e.g. "*.mp3". Quote it to prevent shell expansion.
Paths are relative to --dir. A glob takes precedence over --recurse and conflicts with --max-depth."#
    )]
    #[arg(conflicts_with = "max_depth")]
    pub(super) glob: Option<String>,
}

impl Speaker for MassRenameArgs {
    fn verbosity(&self) -> Verbosity {
        crate::ocd::options::Verbosity::new(self.silent, self.verbosity)
    }
}
