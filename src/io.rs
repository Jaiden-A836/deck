//! Project files, recovery, and exports.

pub mod autosave;
pub mod native;
pub mod pdf;
pub mod pptx;
pub mod raster;
pub mod session;
pub mod svg;

use std::path::Path;

pub fn expand_path(input: &str) -> std::path::PathBuf {
    let input = input.trim();
    if input == "~" {
        return home().unwrap_or_else(|| Path::new("~").to_path_buf());
    }
    if let Some(rest) = input
        .strip_prefix("~/")
        .or_else(|| input.strip_prefix("~\\"))
    {
        if let Some(home) = home() {
            return home.join(rest);
        }
    }
    Path::new(input).to_path_buf()
}

fn home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
}
