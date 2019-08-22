use crate::ocd::config::Verbosity;
use crate::ocd::mrn::lexer::Token;
use crate::ocd::mrn::Rule;
use std::collections::HashMap;
use std::path::PathBuf;

pub fn state(
    config: &crate::ocd::mrn::MassRenameConfig,
    tokens: &Vec<Token>,
    rules: &Vec<Rule>,
    files: &Vec<PathBuf>,
) {
    if let Verbosity::Debug = config.verbosity {
        println!("{:#?}", &config);
        println!("Tokens:\n{:#?}", &tokens);
        println!("Rules:\n{:#?}", &rules);
        println!("Files:\n{:#?}", &files);
    }
}

pub fn result(config: &crate::ocd::mrn::MassRenameConfig, buffer: &HashMap<PathBuf, PathBuf>) {
    if !config.verbosity.is_silent() {
        println!("Result:");
        print_buffer(&buffer);
    }
}

fn print_buffer<S: ::std::hash::BuildHasher>(buffer: &HashMap<PathBuf, PathBuf, S>) {
    for (src, dst) in buffer {
        println!("    {:?} => {:?}", src, dst)
    }
}

pub fn file_move(_config: &crate::ocd::mrn::MassRenameConfig, src: &PathBuf, dst: &PathBuf) {
    println!("Moving\n    {:?}\nto\n    {:?}", src, dst);
}
