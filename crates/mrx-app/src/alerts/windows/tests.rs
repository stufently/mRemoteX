use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ, RegOpenKeyExW};

use super::*;

/// Of the key of the user with this path.
fn open(path: &str) -> u32 {
    let path = HSTRING::from(path);
    let mut key = null_mut();
    // SAFETY: the path ends with NUL and lives until the end of the call. The end of the test
    // program closes the key.
    unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &raw mut key) }
}

/// It also happens at the start of a program that never shows a notification. The documentation
/// does not say what Windows does with a name that it does not know.
#[test]
fn taking_away_and_asking_write_nothing() {
    let app = format!("mRemoteX.Test.{}", std::process::id());
    // An error is fine.
    let _ = clear(&app);
    permission(&app);
    assert_eq!(open("Software"), ERROR_SUCCESS);
    for place in [
        r"Software\Classes\AppUserModelId",
        r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings",
    ] {
        let path = format!(r"{place}\{app}");
        assert_eq!(open(&path), ERROR_FILE_NOT_FOUND, "{path}");
    }
}
