//! How much memory the program uses.

use std::io;

#[derive(Clone, Copy, Debug)]
pub struct MemoryUsage {
    pub private_bytes: u64,
    pub working_set: u64,
}

pub fn memory_usage() -> io::Result<MemoryUsage> {
    Ok(MemoryUsage {
        private_bytes: 0,
        working_set: 0,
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
