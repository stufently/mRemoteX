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

/// A stand-in for development on Linux: private pages in RAM and in swap. The kernel has these
/// numbers ready. `smaps_rollup` would look at every page, and no thread gets memory meanwhile.
#[cfg(not(windows))]
pub fn memory_usage() -> io::Result<MemoryUsage> {
    let text = std::fs::read_to_string("/proc/self/status")?;
    let sum = |names: &[&str]| -> u64 {
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| names.contains(name))
            .filter_map(|(_, value)| value.trim().strip_suffix(" kB")?.parse::<u64>().ok())
            .map(|kilobytes| kilobytes * 1024)
            .sum()
    };
    Ok(MemoryUsage {
        private_bytes: sum(&["RssAnon", "VmSwap"]),
        working_set: sum(&["VmRSS"]),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use mrx_term::{GridSize, Offers, TerminalModel};

    use super::*;
    use crate::test_program::{self, TestProgram, is_started_by_a_test};

    const MB: u64 = 1024 * 1024;

    /// That nothing unused stays allocated is a test of `mrx-term`. This one shows that
    /// Windows gets it back. As in the application, a few threads fill all terminals at
    /// the same time, and another one resizes them.
    fn wider_full_terminals_give_the_memory_back() {
        let private = || memory_usage().unwrap().private_bytes / MB;
        let empty = private();
        let models = [(); 10].map(|()| {
            Mutex::new(TerminalModel::new(
                GridSize::new(120, 34),
                10_000,
                Offers::default(),
            ))
        });
        let line = format!("{}\r\n", "7".repeat(119));
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..2600 {
                        for model in &models {
                            model.lock().unwrap().feed(line.as_bytes());
                        }
                    }
                });
            }
        });
        let full = private();
        let mut wider = Vec::new();
        for model in &models {
            let mut model = model.lock().unwrap();
            model.resize(GridSize::new(121, 34));
            let highest = private();
            model.free_unused();
            wider.push((highest, private()));
        }
        // To see with --nocapture.
        println!("MB: {empty} empty, {full} full, {wider:?} wider");
        // Without freeing it is almost 300 MB more.
        // The allocator of Linux keeps free memory below memory in use.
        let (_, wider) = wider[wider.len() - 1];
        assert!(
            wider < full + 100 || cfg!(not(windows)),
            "{full} MB, then {wider} MB"
        );
    }

    /// In a program of its own: the other tests take and free memory at the same time, those of a
    /// master password 64 MB at once.
    #[test]
    fn memory_is_measured_and_given_back() {
        let program = TestProgram::copy_as(test_program::NAME);
        test_program::run(program.command("memory::tests::a_program_with_full_terminals"));
    }

    /// One after the other: they must not see the memory of each other.
    #[test]
    #[ignore = "memory_is_measured_and_given_back starts it"]
    fn a_program_with_full_terminals() {
        if !is_started_by_a_test() {
            return;
        }
        memory_usage_is_not_zero();
        wider_full_terminals_give_the_memory_back();
    }

    fn memory_usage_is_not_zero() {
        let before = memory_usage().unwrap();
        assert!(before.private_bytes > 0, "{before:?}");
        assert!(before.working_set > 0, "{before:?}");

        // Touched pages count in both numbers.
        let block = std::hint::black_box(vec![1_u8; 64 << 20]);
        let after = memory_usage().unwrap();
        drop(block);
        assert!(
            after.private_bytes >= before.private_bytes + 32 * MB,
            "{after:?}"
        );
        assert!(
            after.working_set >= before.working_set + 32 * MB,
            "{after:?}"
        );
    }
}
