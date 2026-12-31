//! The icon of the notifications. Windows takes it from a file and not from the exe.

use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use mrx_store::{Disk as _, RealDisk, new_name};

const PICTURE: &[u8] = include_bytes!("../../windows/mremotex.png");
const NAME: &str = "mremotex.png";

/// Puts it into this folder, unless it is there as it should be. Whatever has its name is replaced,
/// never written to: it can be a link to a file of somebody else.
pub fn keep(folder: &Path) -> io::Result<PathBuf> {
    let path = folder.join(NAME);
    if !is_there(&path) {
        let mut disk = RealDisk::new(folder);
        disk.write_new(NAME, PICTURE)?;
        disk.rename(&new_name(NAME), NAME)?;
        disk.sync_dir()?;
    }
    Ok(path)
}

/// Reads nothing that has another length, and no more than that.
fn is_there(path: &Path) -> bool {
    let length = PICTURE.len() as u64;
    let is_like_it = |file: fs::Metadata| file.is_file() && file.len() == length;
    let mut picture = Vec::new();
    fs::symlink_metadata(path).is_ok_and(is_like_it)
        && fs::File::open(path)
            .and_then(|file| file.take(length).read_to_end(&mut picture))
            .is_ok()
        && picture == PICTURE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_damaged_picture_is_written() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mremotex.png");
        // The end of the program can cut the writing off.
        let longer = [PICTURE, b"more"].concat();
        for before in [None, Some(&PICTURE[..100]), Some(b""), Some(&longer)] {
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

    /// What is behind the link belongs to somebody else.
    #[cfg(unix)]
    #[test]
    fn a_link_is_replaced_and_its_file_stays() {
        let folder = tempfile::tempdir().unwrap();
        let (path, other) = (folder.path().join(NAME), folder.path().join("other"));
        for content in [&b"of somebody"[..], PICTURE] {
            for link in [std::os::unix::fs::symlink, |from: &Path, to: &Path| {
                fs::hard_link(from, to)
            }] {
                fs::write(&other, content).unwrap();
                link(&other, &path).unwrap();
                keep(folder.path()).unwrap();
                assert!(!path.is_symlink());
                assert_eq!(fs::read(&path).unwrap(), PICTURE);
                assert_eq!(fs::read(&other).unwrap(), content);
                fs::remove_file(&path).unwrap();
            }
        }
    }

    /// An error is an answer, not a panic: the notification comes without the icon.
    #[test]
    fn a_folder_that_is_gone_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        assert!(keep(&folder.path().join("gone")).is_err());
    }
}
