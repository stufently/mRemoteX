//! What the program needs to know about the system it runs on.

mod data_dir;
mod dll_search;
mod local_time;

use std::ffi::OsString;
#[cfg(not(windows))]
use std::path::PathBuf;

#[cfg(windows)]
use crate::strings;
use data_dir::data_dir;
pub use data_dir::{DataDir, NoDataDir};
pub use dll_search::only_system_dlls;
#[cfg(all(test, windows))]
pub use dll_search::tests as dll_tests;
pub use local_time::local_time;

/// The data folder of this program.
pub fn own_data_dir() -> Result<DataDir, NoDataDir> {
    let exe = std::env::current_exe().map_err(NoDataDir::Exe)?;
    data_dir(&exe, app_data().as_deref())
}

#[cfg(windows)]
fn app_data() -> Option<OsString> {
    std::env::var_os("APPDATA")
}

#[cfg(not(windows))]
fn app_data() -> Option<OsString> {
    std::env::var_os("XDG_CONFIG_HOME").or_else(|| {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".config").into_os_string())
    })
}

/// Starts this program once more, with the same arguments. The data folder must be free by now.
pub fn start_again() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let arguments = std::env::args_os().skip(1);
    let mut program = std::process::Command::new(exe);
    program.args(arguments).spawn().map(drop)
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
    // Windows can still name an older build to a single program. The registry has
    // the real one.
    let build = registry_build().unwrap_or_else(|| version.dwBuildNumber.to_string());
    strings::windows(
        &format!("{major}.{minor}.{build}"),
        native_machine(),
        PROGRAM,
    )
}

#[cfg(windows)]
const PROGRAM: &str = if cfg!(target_arch = "aarch64") {
    "ARM64"
} else {
    "x64"
};

#[cfg(windows)]
fn registry_build() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows_sys::w;

    let mut text = [0_u16; 16];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: both names end with a zero, and `size` is the size of `text` in bytes.
    let error = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    let text = String::from_utf16_lossy(&text);
    let build = text.trim_end_matches('\0');
    (error == 0 && build.parse::<u32>().is_ok()).then(|| build.to_owned())
}

/// The processor of the computer. An x64 program also runs on ARM64, in emulation.
#[cfg(windows)]
fn native_machine() -> &'static str {
    use windows_sys::Win32::System::SystemInformation::{
        IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};

    let (mut process, mut native) = (0, 0);
    // SAFETY: both pointers are valid.
    let done =
        unsafe { IsWow64Process2(GetCurrentProcess(), &raw mut process, &raw mut native) } != 0;
    match native {
        IMAGE_FILE_MACHINE_AMD64 if done => "x64",
        IMAGE_FILE_MACHINE_ARM64 if done => "ARM64",
        _ => strings::UNKNOWN_PROCESSOR,
    }
}

#[cfg(not(windows))]
pub fn os_version() -> String {
    std::env::consts::OS.to_owned()
}

/// How many lines one notch of the wheel scrolls. GPUI multiplies by it, and programs in
/// the terminal count notches.
#[cfg(windows)]
pub fn wheel_lines() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETWHEELSCROLLLINES, SystemParametersInfoW,
    };

    let mut lines = 3_u32;
    // SAFETY: this setting is one u32, and the pointer to it is valid.
    unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0) };
    // The wheel can be turned off.
    lines.max(1)
}

#[cfg(not(windows))]
pub fn wheel_lines() -> u32 {
    3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_facts_are_known() {
        let path = own_data_dir().unwrap().path;
        assert!(path.is_absolute(), "{path:?}");
        assert!(path.ends_with("mRemoteX"), "{path:?}");
        let system = os_version();
        // To see with --nocapture what CI runs on.
        println!("{system}");
        if cfg!(windows) {
            assert!(system.starts_with("Windows 10.0."), "{system}");
            assert!(!system.contains("unknown"), "{system}");
        }
    }
}
