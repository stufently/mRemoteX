//! The time of a file as a person knows it.

use std::time::{SystemTime, UNIX_EPOCH};

/// Such as "2026-12-25 20:21", in the time zone of the computer.
#[cfg(windows)]
pub fn local_time(time: SystemTime) -> String {
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

    // Windows counts units of 100 ns from the year 1601.
    const FROM_1601_TO_1970: u64 = 11_644_473_600 * 10_000_000;
    let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let ticks = since_1970.as_nanos() as u64 / 100 + FROM_1601_TO_1970;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: all pointers are valid. A null time zone means the one of the computer.
    let known = unsafe {
        FileTimeToSystemTime(&raw const file, &raw mut utc) != 0
            && SystemTimeToTzSpecificLocalTime(null(), &raw const utc, &raw mut local) != 0
    };
    match known {
        true => format!(
            "{}-{:02}-{:02} {:02}:{:02}",
            local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
        ),
        false => "unknown".to_owned(),
    }
}

/// The program is for Windows. Elsewhere it only has to build.
#[cfg(not(windows))]
pub fn local_time(time: SystemTime) -> String {
    let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{} s after 1970", since_1970.as_secs())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_time_is_shown_to_the_minute() {
        // 2026-12-25 12:34 UTC. No time zone is more than a day away.
        let time = UNIX_EPOCH + Duration::from_secs(1_798_202_040);
        let text = local_time(time);
        if cfg!(windows) {
            assert!(text.starts_with("2026-12-2"), "{text}");
            assert_eq!(text.len(), "2026-12-25 20:21".len(), "{text}");
        }
    }
}
