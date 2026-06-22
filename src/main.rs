// [x] rename to ocd
// [x] break out lexer into module
// [x] break out parser into module
// [x] break out config into module
// [x] make everything part of the mmv subcommand
// [x] fix clippy cyclomatic complexity warning
// [x] rename all the substitute commands to replace
// [x] implement lower case
// [x] fix bug: "./.gitignore" => "././.gitignore"
// [x] make sure that rules apply only to the filename and not to the entire path nor the extension
// [x] implement file move
// [x] implement upper case
// [X] DRY lexer
// [x] mmv tests
// [x] ask for user input
// [x] unbuffered input
// [x] refactor config
// [x] rename mmv (mass move) to mrn (mass rename)
// [x] output usage if no command given
// [x] use clap yaml loader
// [x] copy directory, mode and verbose flags to each subcommand
// [x] implement file renaming
// [x] implement yes mode
// [x] implement silent mode
// [x] implement git renaming
// [x] implement undo script
// [x] implement replace
// [x] implement substitute dash period
// [x] implement substitute dash space
// [x] implement substitute dash underscore
// [x] implement substitute period dash
// [x] implement substitute period space
// [x] implement substitute period underscore
// [x] implement substitute space dash
// [x] implement substitute space period
// [x] implement substitute space underscore
// [x] implement substitute underscore dash
// [x] implement substitute underscore period
// [x] implement substitute underscore space
// [x] implement sentence case
// [x] implement title case
// [ ] implement camelcase join
// [ ] implement camelcase split
// [x] implement extension remove
// [x] implement extension add
// [x] implement insert
// [x] implement delete
// [x] implement sanitize
// [ ] document pattern match
// [ ] implement pattern match
// [ ] implement interactive tokenization
// [ ] implement interactive pattern match
// [ ] add readme
// [ ] add license
// [ ] publish on crates.io
// [ ] set up travis
// [ ] set up appveyor
// [ ] document everything with rustdoc
//
// BUGS
// [x] extension removal
//
// OUTPUT
// [ ] for each print determine the verbosity level
// [ ] improve error message when running with 'i text 0'
//     the lexer errors, when it should report that a string was expected
// [ ] same thing for extension add, with 'ea txt', it doesn't clearly state
//     that strings must be enclosed in quotes
// [ ] pretty output (table like bat)
//     if the two filenames + separation exceed terminal column width, use two
//     lines and separate from previous and following file with a blank line
// [ ] progress bar
// [ ] better error handling in tokenizer, parser, and file listing (boxed errors)
//     allow for printing error context
//
// FEATURES
// [x] incorporate image sorter code under a new date_sort command
//   [x] add tss config to yaml
//   [x] add tss code
//   [x] improve code a bit, address TODO comments
//   [ ] add exif info if file name does not match a date regex
//   [ ] add tss tests
// [ ] sort and process files in the buffer in natural order before applying rules
// [ ] incorporate fix_tags code under a new id3 command
// [ ] incorporate elephant
//
// OPTIMIZATION
// [ ] profile
// [ ] filter non-changed filenames from buffer
// [ ] analyze string usage and mutate in place where possible
// [ ] parallelize renaming
//
// CODE
// [ ] improve help when no command given
//     https://stackoverflow.com/questions/54837057/how-can-i-display-help-after-calling-claps-get-matches
//     https://stackoverflow.com/questions/49290526/is-there-any-straightforward-way-for-clap-to-display-help-when-no-command-is-pro
//     https://docs.rs/clap/2.31.1/clap/enum.AppSettings.html#variant.ArgRequiredElseHelp
// [ ] lexer failure tests
// [ ] parser failure tests
// [ ] assert_cli tests
// [ ] use the enum sort macro
// [ ] reorder match branches to match enum order
// [ ] reduce the amount of code
// [ ] refactor case join/split commands
//     separator                           | capitalization
//     camel (lower/upper case boundary)   | lower
//     snake (underscore)                  | upper
//     kebab (dash)                        | title (first letter of every word capitalized)
//                                         | literary (first letter of every word capitalized except for...)
//                                         | sentence (first letter of first word capitalized, rest lower)
//                                         | invert (lower to upper and upper to lower)

mod ocd;

#[macro_use]
extern crate clap;
extern crate exif;
extern crate lazy_static;
extern crate regex;
extern crate walkdir;

use crate::ocd::config::Config;
use crate::ocd::Command;
use std::process;

fn main() {
    let config = Config::new().with_args().unwrap_or_else(|error| {
        eprintln!("{}", error);
        process::exit(1)
    });

    match config.subcommand {
        Some(Command::MassRename { ref config }) => {
            if let Err(reason) = crate::ocd::mrn::run(config) {
                eprintln!("{}", reason);
                process::exit(1)
            }
        }
        Some(Command::TimeStampSort { ref config }) => {
            if let Err(reason) = crate::ocd::tss::run(config) {
                eprintln!("{}", reason);
                process::exit(1)
            }
        }
        None => {}
    }
}
