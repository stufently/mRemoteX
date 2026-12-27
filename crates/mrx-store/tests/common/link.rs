//! Links to files, on every system.

use std::path::Path;

#[cfg(unix)]
pub fn link(target: &Path, name: &Path) {
    std::os::unix::fs::symlink(target, name).unwrap();
}

#[cfg(windows)]
pub fn link(target: &Path, name: &Path) {
    std::os::windows::fs::symlink_file(target, name).unwrap();
}
