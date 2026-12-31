//! Showing a file or folder in the system file manager.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

/// Opens the folder containing `path` with it selected.
#[cfg(windows)]
pub fn reveal(path: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;

    // Also turns forward slashes into the backslashes Explorer needs.
    let path = std::path::absolute(path)?;
    // Explorer parses its own command line, so the quoting must be exact.
    Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .context("cannot open Explorer")?;
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal(path: &Path) -> Result<()> {
    let folder = path.parent().context("no folder to show")?;
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(folder)
        .spawn()
        .context("cannot open the folder")?;
    Ok(())
}
