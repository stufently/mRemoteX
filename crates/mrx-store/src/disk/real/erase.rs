//! Deleting files.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use super::{Found, open, system};
use crate::disk::{Erased, Fingerprint};

pub(super) fn erase(path: &Path) -> io::Result<Erased> {
    let erased = match system::open_to_erase(path)? {
        Found::Nothing => return Ok(Erased::Data),
        Found::Link => Erased::LinkOnly,
        Found::File(file) => {
            empty(&file)?;
            Erased::Data
        }
    };
    remove(path)?;
    Ok(erased)
}

/// See `Disk::erase_if`. The content is compared and emptied through one open file. On Windows
/// nobody else can write, delete or replace it meanwhile. Unix has no such lock: what a program
/// writes into this very file between the two is lost.
pub(super) fn erase_if(path: &Path, expected: Option<&Fingerprint>) -> io::Result<Option<Erased>> {
    let is_expected = |now: Option<Fingerprint>| now.is_none() || now.as_ref() == expected;
    let look = || open(path)?.map_or(Ok(None), Fingerprint::of_file);
    let mut file = match system::open_to_compare(path) {
        Ok(Found::Nothing) => return Ok(Some(Erased::Data)),
        Ok(Found::Link) => return erase_link(path, || look().is_ok_and(is_expected)),
        Ok(Found::File(file)) => file,
        // The right one, but it cannot be erased, or nobody knows which one.
        Err(error) if look().is_ok_and(is_expected) => return Err(error),
        Err(_) => return Ok(None),
    };
    if !Fingerprint::of_file(&mut file).is_ok_and(is_expected) {
        return Ok(None);
    }
    empty(&file)?;
    drop(file);
    // The name can only go after the file is closed. A file that has taken the name by now stays.
    // One that takes it between this look and the next line is deleted: no function of Rust
    // deletes the name of an open file.
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Some(Erased::Data)),
        now => {
            let now = now?;
            if !now.is_file() || now.len() != 0 {
                return Ok(None);
            }
        }
    }
    remove(path)?;
    Ok(Some(Erased::Data))
}

/// The content is somebody else's and stays, so only the name is at stake. Looking at the content
/// takes a while, and a file that takes the place of the link meanwhile has the only copy of its
/// own. So afterwards the name must still be a link, and lead to the same place. What takes its
/// place between this look and the deletion is lost, as in `erase_if`.
fn erase_link(path: &Path, is_expected: impl FnOnce() -> bool) -> io::Result<Option<Erased>> {
    // None for a hard link: that one has no place, but another name has its content.
    let place = || fs::read_link(path).ok();
    let before = place();
    if !is_expected() {
        return Ok(None);
    }
    let is_same = match system::is_link(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Some(Erased::LinkOnly));
        }
        is_link => is_link? && place() == before,
    };
    if !is_same {
        return Ok(None);
    }
    remove(path)?;
    Ok(Some(Erased::LinkOnly))
}

fn empty(file: &File) -> io::Result<()> {
    file.set_len(0)?;
    file.sync_all()
}

/// A name that somebody else has removed by now is gone, too.
fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file as symlink;

    use super::*;

    /// Reading what a link leads to takes a while.
    #[test]
    fn what_takes_the_place_of_a_link_stays() {
        type Act = fn(&Path, &Path, &Path);
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let (target, other, name) = (at("target"), at("other"), at("name"));
        let links: [Act; 2] = [
            |target, _, name| symlink(target, name).unwrap(),
            |target, _, name| fs::hard_link(target, name).unwrap(),
        ];
        // Whether the name goes, for each kind of link.
        let meanwhile: [(Act, [bool; 2]); 5] = [
            (|_, _, _| {}, [true; 2]),
            (|_, _, name| fs::remove_file(name).unwrap(), [true; 2]),
            (
                |_, _, name| {
                    fs::remove_file(name).unwrap();
                    fs::write(name, "theirs").unwrap();
                },
                [false; 2],
            ),
            (
                |_, other, name| {
                    fs::remove_file(name).unwrap();
                    symlink(other, name).unwrap();
                },
                [false; 2],
            ),
            // A hard link is the only name of the content by now.
            (
                |target, _, _| fs::remove_file(target).unwrap(),
                [true, false],
            ),
        ];
        for (link, make) in links.into_iter().enumerate() {
            for (case, (act, erased)) in meanwhile.into_iter().enumerate() {
                let context = format!("link {link}, case {case}");
                let _ = fs::remove_file(&name);
                fs::write(&target, "seen").unwrap();
                fs::write(&other, "seen").unwrap();
                make(&target, &other, &name);
                let result = erase_link(&name, || {
                    act(&target, &other, &name);
                    true
                });
                let expected = erased[link].then_some(Erased::LinkOnly);
                assert_eq!(result.unwrap(), expected, "{context}");
                assert_eq!(name.symlink_metadata().is_ok(), !erased[link], "{context}");
            }
        }
    }

    /// Somebody else was faster.
    #[test]
    fn a_name_that_has_gone_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        assert!(remove(&dir.path().join("gone")).is_ok());
        assert!(remove(dir.path()).is_err());
    }
}
