//! What Windows knows of the program behind a notification. GPUI writes the name there.

use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;

use windows::core::HSTRING;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows_sys::w;

use crate::alerts::icon;

/// The picture gets a file in this folder, and Windows the path to it. It belongs to the user and
/// not to the computer.
pub fn give_icon(app: &str, folder: &Path) -> io::Result<()> {
    let picture = icon::keep(folder)?;
    let key = HSTRING::from(key(app));
    let picture: Vec<u16> = picture.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both names and the text end with NUL and live until the end of the call. The size
    // is that of the text in bytes. The key is made if it is not there.
    let error = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            w!("IconUri"),
            REG_SZ,
            picture.as_ptr().cast(),
            size_of_val(&*picture) as u32,
        )
    };
    match error {
        ERROR_SUCCESS => Ok(()),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}

fn key(app: &str) -> String {
    format!(r"Software\Classes\AppUserModelId\{app}")
}

#[cfg(test)]
mod tests {
    use std::ptr::null_mut;

    use windows_sys::Win32::System::Registry::{RRF_RT_REG_SZ, RegDeleteKeyW, RegGetValueW};

    use super::*;

    #[test]
    fn windows_finds_the_picture() {
        let app = format!("mRemoteX.Icon.{}", std::process::id());
        let folder = tempfile::tempdir().unwrap();
        let given = give_icon(&app, folder.path());
        let key = HSTRING::from(key(&app));
        let mut text = [0_u16; 1000];
        let mut size = size_of_val(&text) as u32;
        // SAFETY: the names end with NUL, and `size` is the size of `text` in bytes.
        let (read, deleted) = unsafe {
            let read = RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                w!("IconUri"),
                RRF_RT_REG_SZ,
                null_mut(),
                text.as_mut_ptr().cast(),
                &raw mut size,
            );
            (read, RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr()))
        };
        given.unwrap();
        assert_eq!((read, deleted), (ERROR_SUCCESS, ERROR_SUCCESS));
        let path = String::from_utf16(&text[..size as usize / 2 - 1]).unwrap();
        assert_eq!(Path::new(&path), folder.path().join("mremotex.png"));
        assert!(Path::new(&path).is_file());
    }
}
