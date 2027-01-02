use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_READ, GetFileInformationByHandle, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    MoveFileExW,
};

use super::Found;

/// The longest pause before another attempt. All of them take a second.
const LONGEST_PAUSE: Duration = Duration::from_millis(512);

/// Fails if the name is taken, also by a link.
pub(super) fn create(path: &Path) -> io::Result<File> {
    File::options().write(true).create_new(true).open(path)
}

/// Unlike `fs::rename`, asks Windows to wait for the disk. Also unlike it, this replaces no
/// file that is open, however it was opened.
pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide(from), wide(to));
    patiently(|| {
        // SAFETY: both texts end with a zero and live until the call returns.
        let renamed = unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        match renamed {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    })
}

/// In the moment in which a file is replaced, Windows lets nobody open it.
pub(super) fn open_to_read(path: &Path) -> io::Result<File> {
    patiently(|| File::open(path))
}

/// An antivirus or a program that synchronizes the folder can have a file open for a moment, so this
/// tries again.
fn patiently<T>(attempt: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let mut pause = Duration::from_millis(1);
    loop {
        let error = match attempt() {
            Err(error) => error,
            done => return done,
        };
        let code = error.raw_os_error().map(i32::cast_unsigned);
        let busy = matches!(code, Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION));
        if !busy || pause > LONGEST_PAUSE {
            return Err(error);
        }
        thread::sleep(pause);
        pause *= 2;
    }
}

/// Windows has no documented way for a program without special rights.
pub(super) fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

pub(super) fn is_link(path: &Path) -> io::Result<bool> {
    let mut options = File::options();
    // Works also while another program does not share the content.
    options
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    leads_elsewhere(&options.open(path)?)
}

pub(super) fn open_to_erase(path: &Path) -> io::Result<Found> {
    find(path, File::options().write(true))
}

/// Until the file is closed nobody else can write, delete or replace it.
pub(super) fn open_to_compare(path: &Path) -> io::Result<Found> {
    let mut options = File::options();
    find(
        path,
        options.read(true).write(true).share_mode(FILE_SHARE_READ),
    )
}

fn find(path: &Path, options: &mut OpenOptions) -> io::Result<Found> {
    // Opens a link itself and not its target.
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    let file = match options.open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Found::Nothing),
        file => file?,
    };
    if leads_elsewhere(&file)? {
        Ok(Found::Link)
    } else {
        Ok(Found::File(file))
    }
}

/// The file must be open as a link and not as its target.
fn leads_elsewhere(file: &File) -> io::Result<bool> {
    Ok(file.metadata()?.is_symlink() || names(file)? != 1)
}

/// How many hard links lead to the file.
fn names(file: &File) -> io::Result<u32> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open as long as `file`, and the structure is ours.
    let read = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut information) };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(information.nNumberOfLinks)
}

/// For Windows, with a zero at the end. The full path of the folder has no limit of 260
/// characters.
fn wide(path: &Path) -> Vec<u16> {
    let full = path.parent().zip(path.file_name()).and_then(|(dir, name)| {
        let dir = fs::canonicalize(dir).ok()?;
        Some(dir.join(name))
    });
    let path = full.as_deref().unwrap_or(path);
    path.as_os_str().encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Between the look and the erasing nobody can put something else there.
    #[test]
    fn a_compared_file_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let (path, theirs) = (dir.path().join("file"), dir.path().join("theirs"));
        fs::write(&path, "seen").unwrap();
        fs::write(&theirs, "theirs").unwrap();
        let Ok(Found::File(file)) = open_to_compare(&path) else {
            panic!("it is not a file");
        };
        assert!(File::options().write(true).open(&path).is_err());
        assert!(fs::rename(&theirs, &path).is_err());
        assert!(fs::remove_file(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"seen");
        drop(file);
        fs::rename(&theirs, &path).unwrap();
    }
}
