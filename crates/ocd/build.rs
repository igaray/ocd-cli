//! Build script: generates the LALRPOP parsers and sets `VERSION_STR`, the
//! crate version followed by the current git commit hash.

use std::process::Command;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    lalrpop::Configuration::new().process_current_dir()?;

    println!("cargo:rerun-if-changed=src/ocd/mrn/lalrpop/mrn_parser.lalrpop");
    let version_string = git_version().map_or_else(
        || env!("CARGO_PKG_VERSION").to_string(),
        |hash| format!("{}-{}", env!("CARGO_PKG_VERSION"), hash),
    );
    println!("cargo:rustc-env=VERSION_STR={version_string}");
    Ok(())
}

// HEAD changes on checkout, but a commit normally updates only the branch
// ref. Ask Git for both paths so linked worktrees use the shared refs.
fn git_version() -> Option<String> {
    let hash = git(&["rev-parse", "--verify", "HEAD"])?;
    let head = git(&["rev-parse", "--git-path", "HEAD"])?;
    println!("cargo:rerun-if-changed={head}");
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"])
        && let Some(path) = git(&["rev-parse", "--git-path", &branch])
    {
        // A packed ref may become loose on the very next commit.
        println!("cargo:rerun-if-changed={path}");
    }
    Some(hash)
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}
