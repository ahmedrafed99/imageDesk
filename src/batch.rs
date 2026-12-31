//! Converting many files at once, shared by the window and the CLI.

use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};

use crate::export::{self, ExportOptions};
use crate::formats::Format;
use crate::load::load;

/// `photo.png` converted to JPEG becomes `photo.jpg`, next to the source
/// unless `folder` is given.
pub fn output_path(input: &Path, format: Format, folder: Option<&Path>) -> PathBuf {
    let named = input.with_extension(format.extension());
    match (folder, named.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => named,
    }
}

/// Converts one file and returns where it went. Existing files are kept
/// unless `overwrite` is set.
pub fn convert(
    input: &Path,
    format: Format,
    folder: Option<&Path>,
    options: &ExportOptions,
    overwrite: bool,
) -> Result<PathBuf> {
    let output = output_path(input, format, folder);
    ensure!(
        overwrite || !output.exists(),
        "{} already exists",
        output.display()
    );
    export::save(&load(input)?, &output, format, options)?;
    Ok(output)
}
