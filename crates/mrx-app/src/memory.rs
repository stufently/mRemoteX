//! How much memory the program uses.

use std::io;

#[derive(Clone, Copy, Debug)]
pub struct MemoryUsage {
    /// Memory that belongs to this process alone, also when it is swapped out.
    pub private_bytes: u64,
    /// What is in RAM right now.
    pub working_set: u64,
}

#[cfg(windows)]
pub fn memory_usage() -> io::Result<MemoryUsage> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the pointer is valid for `size` bytes. The function is declared for
    // the shorter structure and takes the longer one if the size says so.
    let done =
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), size) };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(MemoryUsage {
        private_bytes: counters.PrivateUsage as u64,
        working_set: counters.WorkingSetSize as u64,
    })
}

/// A stand-in for development on Linux: private pages in RAM and in swap.
#[cfg(not(windows))]
pub fn memory_usage() -> io::Result<MemoryUsage> {
    let text = std::fs::read_to_string("/proc/self/smaps_rollup")?;
    let sum = |names: &[&str]| -> u64 {
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| names.contains(name))
            .filter_map(|(_, value)| value.trim().strip_suffix(" kB")?.parse::<u64>().ok())
            .map(|kilobytes| kilobytes * 1024)
            .sum()
    };
    Ok(MemoryUsage {
        private_bytes: sum(&["Private_Clean", "Private_Dirty", "Swap"]),
        working_set: sum(&["Rss"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_usage_is_not_zero() {
        const MB: u64 = 1024 * 1024;
        let before = memory_usage().unwrap();
        assert!(before.private_bytes > 0, "{before:?}");
        assert!(before.working_set > 0, "{before:?}");

        // Touched pages count in both numbers.
        let block = std::hint::black_box(vec![1_u8; 64 << 20]);
        let after = memory_usage().unwrap();
        drop(block);
        assert!(after.private_bytes >= before.private_bytes + 32 * MB);
        assert!(after.working_set >= before.working_set + 32 * MB);
    }
}
