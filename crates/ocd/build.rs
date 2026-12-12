//! Build script: generates the LALRPOP parsers and sets `VERSION_STR`, the
//! crate version followed by the current git commit hash.

use clap::crate_version;
use std::process::Command;

fn main() {
    // Set up LALRPOP.
    let lalrpop_config = lalrpop::Configuration::new()
        .log_verbose()
        .process_current_dir();
    match lalrpop_config {
        Ok(x) => {
            println!("LALRPOP build ran correctly:\n{:?}", x);
        }
        Err(e) => {
            eprintln!("Error while running LALRPOP during build: {:?}", e);
        }
    }

    // Append the current git commit hash to the version. Without git, or
    // outside a git checkout (for example a published crate), the version is
    // the plain crate version.
    let git_hash = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|hash| hash.trim().to_string())
        .filter(|hash| !hash.is_empty());
    let version_string = match git_hash {
        Some(hash) => format!("{}-{}", crate_version!(), hash),
        None => crate_version!().to_string(),
    };
    println!("cargo:rustc-env=VERSION_STR={}", version_string);
}
