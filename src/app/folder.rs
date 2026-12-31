//! The other images next to the open one, for previous/next.

use std::path::{Path, PathBuf};

use imagedesk::formats;

/// Images in the same folder as `current`, in name order.
pub fn siblings(current: &Path) -> Vec<PathBuf> {
    let folder = match current.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| formats::can_open_path(path) && path.is_file())
        .collect();
    files.sort_by_cached_key(|path| natural_key(path));
    files
}

/// Sorts `img2` before `img10`, ignoring case, like Explorer does.
fn natural_key(path: &Path) -> Vec<(u128, String)> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let mut key = Vec::new();
    let mut rest = name.as_str();
    while !rest.is_empty() {
        let text_end = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let (text, tail) = rest.split_at(text_end);
        let digits_end = tail
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(tail.len());
        let (digits, tail) = tail.split_at(digits_end);
        key.push((0, text.to_owned()));
        key.push((digits.parse().unwrap_or(0), String::new()));
        rest = tail;
    }
    key
}
