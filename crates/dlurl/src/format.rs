//! Mandatory Markdown formatting with the external `rumdl` executable.

use crate::storage::remove_temporary_file;
use anyhow::{Context, Result, anyhow};
use std::{path::Path, time::Duration};
use tokio::process::Command;
use uuid::Uuid;

pub async fn run_rumdl(markdown_path: &Path, timeout: Duration) -> Result<()> {
    // Format a sibling copy so formatter failure cannot corrupt the saved Markdown.
    let staging = markdown_path.with_file_name(format!(".dlurl-{}.md", Uuid::now_v7()));
    let result = async {
        tokio::fs::copy(markdown_path, &staging)
            .await
            .with_context(|| format!("failed to stage {} for rumdl", markdown_path.display()))?;
        let output = tokio::time::timeout(
            timeout,
            Command::new("rumdl")
                .arg("fmt")
                .arg(&staging)
                .kill_on_drop(true)
                .output(),
        )
        .await
        .with_context(|| format!("`rumdl fmt` timed out after {} seconds", timeout.as_secs()))?
        .context("failed to invoke `rumdl fmt`; install rumdl and ensure it is on PATH")?;

        if !output.status.success() {
            return Err(anyhow!(
                "`rumdl fmt` failed with status {}\nstdout:\n{}\nstderr:\n{}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        tokio::fs::File::open(&staging)
            .await
            .context("failed to open formatted Markdown for syncing")?
            .sync_all()
            .await
            .context("failed to sync formatted Markdown")?;
        tokio::fs::rename(&staging, markdown_path)
            .await
            .with_context(|| format!("failed to publish formatted {}", markdown_path.display()))?;
        Ok(())
    }
    .await;
    if result.is_err() {
        remove_temporary_file(&staging).await;
    }
    result.with_context(|| {
        format!(
            "formatting failed; unformatted Markdown retained at {}",
            markdown_path.display()
        )
    })
}
