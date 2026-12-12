//! Main OCD module.
//!
//! `cli` defines the command line. `mrn`, `tss` and `pkb` are the subcommands.
//! `plan`, `files`, `prompt`, `options` and `date` are shared by them.

pub mod cli;
mod date;
mod files;
pub mod mrn;
mod options;
pub mod pkb;
mod plan;
mod prompt;
pub mod tss;
