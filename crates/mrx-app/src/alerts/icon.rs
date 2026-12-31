//! The icon of the notifications. Windows takes it from a file and not from the exe.

use std::path::{Path, PathBuf};
use std::{fs, io};

const PICTURE: &[u8] = include_bytes!("../../windows/mremotex.png");
const NAME: &str = "mremotex.png";

/// Writes it into this folder, unless it is there as it should be.
pub fn keep(folder: &Path) -> io::Result<PathBuf> {
    let path = folder.join(NAME);
    if !fs::read(&path).is_ok_and(|picture| picture == PICTURE) {
        fs::write(&path, PICTURE)?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_damaged_picture_is_written() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mremotex.png");
        // The end of the program can cut the writing off.
        for before in [None, Some(&PICTURE[..100]), Some(b"")] {
            if let Some(before) = before {
                fs::write(&path, before).unwrap();
            }
            assert_eq!(keep(folder.path()).unwrap(), path);
            assert_eq!(fs::read(&path).unwrap(), PICTURE);
        }
    }

    #[test]
    fn a_picture_that_is_there_stays_untouched() {
        let folder = tempfile::tempdir().unwrap();
        let path = keep(folder.path()).unwrap();
        // Writing would fail.
        let mut rights = fs::metadata(&path).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&path, rights.clone()).unwrap();
        assert_eq!(keep(folder.path()).unwrap(), path);
        // Windows does not delete it otherwise.
        #[expect(clippy::permissions_set_readonly_false, reason = "a test file")]
        rights.set_readonly(false);
        fs::set_permissions(&path, rights).unwrap();
    }

    /// An error is an answer, not a panic: the notification comes without the icon.
    #[test]
    fn a_folder_that_is_gone_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        assert!(keep(&folder.path().join("gone")).is_err());
    }
}
