//! Where Mosaic apps keep their data, and writing it without leaving half
//! a file behind.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `$XDG_DATA_HOME/mosaic`, or `~/.local/share/mosaic`.
pub fn data_dir() -> PathBuf {
    std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share"))
        .join("mosaic")
}

/// Write then rename, so a crash never leaves half a file.
pub fn write_atomically(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, text).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

pub fn modified_at(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}
