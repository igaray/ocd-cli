//! Interactive prompts.

use dialoguer::Confirm;
use dialoguer::Input;

/// Asks the user for confirmation before proceeding.
pub(crate) fn user_confirm() -> bool {
    Confirm::new()
        .with_prompt("Do you want to continue?")
        .interact()
        .unwrap_or(false)
}

pub(crate) fn user_input() -> String {
    Input::new().with_prompt(">").interact_text().unwrap()
}
