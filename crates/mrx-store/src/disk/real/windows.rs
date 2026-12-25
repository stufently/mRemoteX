use std::fs::{self, File};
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
    GetFileInformationByHandle, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

use super::Found;

/// The longest pause before another attempt to rename. All of them take a second.
const LONGEST_PAUSE: Duration = Duration::from_millis(512);

/// Fails if the name is taken, also by a link.
pub(super) fn create(path: &Path) -> io::Result<File> {
    File::options().write(true).create_new(true).open(path)
}

/// Unlike `fs::rename`, asks Windows to wait for the disk. Also unlike it, this replaces no
/// file that is open, however it was opened. An antivirus or a program that synchronizes
/// the folder can have it open for a moment, so this tries again.
pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide(from), wide(to));
    let mut pause = Duration::from_millis(1);
    loop {
        // SAFETY: both texts end with a zero and live until the call returns.
        let renamed = unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if renamed != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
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
    let mut options = File::options();
    // Opens a link itself and not its target.
    options
        .write(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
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
