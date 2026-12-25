//! Numbers with their units.

use std::time::Duration;

use mrx_term::GridSize;

/// As Windows counts: 1 MB is 1024 × 1024 bytes.
pub fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024. * 1024.))
}

pub fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.)
}

pub fn seconds(time: Duration) -> String {
    format!("{:.2} s", time.as_secs_f64())
}

pub fn grid(size: GridSize) -> String {
    format!("{} x {}", size.cols, size.rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_readable() {
        assert_eq!(percent(1.25), "125%");
        assert_eq!(seconds(Duration::from_millis(2505)), "2.50 s");
        assert_eq!(mb(1024 * 1024 * 3 / 2), "1.5 MB");
    }
}
