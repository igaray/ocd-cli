//! Command-line arguments of `ocd mrn`.

use crate::ocd::options::Mode;
use clap::Args;

/// Arguments to the Mass Re-Name
#[derive(Clone, Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct MassRenameArgs {
    #[command(flatten)]
    pub(super) ordering: crate::ocd::ordering::SortOptions,
    #[command(flatten)]
    pub(super) output: crate::ocd::options::OutputArgs,

    #[command(flatten)]
    pub(super) traversal: crate::ocd::selection::Traversal,

    #[command(flatten)]
    pub(super) execution: crate::ocd::options::ExecutionArgs,

    #[arg(
        long,
        help = "Reject interactive reorder (o). Use --yes separately to skip confirmation."
    )]
    pub(super) noui: bool,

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
o                    Interactive reorder, see documentation on use.
p <match> <replace>  Pattern match, see documentation on use."#)]
    pub(super) input: String,

    #[arg(
        help = r#"Optional positional glob, e.g. "*.mp3". Quote it to prevent shell expansion.
Paths are relative to --dir. A glob takes precedence over --recurse and conflicts with --max-depth."#
    )]
    #[arg(conflicts_with = "max_depth")]
    pub(super) glob: Option<String>,
}
