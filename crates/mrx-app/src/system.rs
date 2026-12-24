//! What the program needs to know about the system it runs on.

use std::ffi::OsString;
use std::path::PathBuf;

/// `%APPDATA%\mRemoteX\known_hosts.json`. `None` if the system does not say where
/// programs keep their data.
pub fn known_hosts_path() -> Option<PathBuf> {
    let dir = data_dir().filter(|dir| !dir.is_empty())?;
    Some(PathBuf::from(dir).join("mRemoteX").join("known_hosts.json"))
}

#[cfg(windows)]
fn data_dir() -> Option<OsString> {
    std::env::var_os("APPDATA")
}

#[cfg(not(windows))]
fn data_dir() -> Option<OsString> {
    std::env::var_os("XDG_CONFIG_HOME").or_else(|| {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".config").into_os_string())
    })
}

/// Name and version of the system for the report.
#[cfg(windows)]
pub fn os_version() -> String {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // Unlike GetVersionExW, this function does not hide the version from programs
    // without a manifest.
    // SAFETY: the pointer is valid, and the size of the structure is set.
    if unsafe { RtlGetVersion(&raw mut version) } != 0 {
        return "Windows".to_owned();
    }
    let (major, minor) = (version.dwMajorVersion, version.dwMinorVersion);
    format!("Windows {major}.{minor}.{}", version.dwBuildNumber)
}

#[cfg(not(windows))]
pub fn os_version() -> String {
    std::env::consts::OS.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_facts_are_known() {
        let path = known_hosts_path().unwrap();
        assert!(path.is_absolute(), "{path:?}");
        assert!(path.ends_with("mRemoteX/known_hosts.json"), "{path:?}");
        if cfg!(windows) {
            assert!(os_version().starts_with("Windows 10.0."));
        }
    }
}
