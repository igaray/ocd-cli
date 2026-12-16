//! Interactive prompts.

use anyhow::Context;
use anyhow::Result;
use dialoguer::Confirm;
use dialoguer::Input;

/// Asks the user for confirmation before proceeding.
pub fn user_confirm() -> bool {
    Confirm::new()
        .with_prompt("Do you want to continue?")
        .interact()
        .unwrap_or(false)
}

pub fn reorder_input(filename: &str, indices: &str) -> Result<String> {
    eprintln!("    {filename}");
    eprintln!("    {indices}");
    Input::new()
        .with_prompt(">")
        .interact_text()
        .context("failed to read input")
}
