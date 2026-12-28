//! How far a long work is, from its thread to the window.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tokio::sync::watch;

/// For each number the window is drawn again, and a screen reader hears of it.
const STEP: Duration = Duration::from_millis(100);

pub(super) struct Progress {
    news: watch::Sender<(usize, usize)>,
    told: Mutex<Instant>,
}

impl Progress {
    /// Begins with none out of `all`.
    pub(super) fn new(all: usize, now: Instant) -> (Self, watch::Receiver<(usize, usize)>) {
        let (news, receiver) = watch::channel((0, all));
        let told = Mutex::new(now);
        (Self { news, told }, receiver)
    }

    /// Most of the numbers are left out: they come faster than anybody can read. The last one
    /// is always told.
    pub(super) fn tell(&self, done: usize, all: usize, now: Instant) {
        if let Ok(mut told) = self.told.lock()
            && (done == all || now.saturating_duration_since(*told) >= STEP)
        {
            *told = now;
            self.news.send_replace((done, all));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_hears_a_few_numbers_in_a_second() {
        let start = Instant::now();
        let (progress, mut news) = Progress::new(1000, start);
        let mut heard = Vec::new();
        for done in 1..=1000 {
            progress.tell(done, 1000, start + Duration::from_millis(done as u64));
            if news.has_changed().unwrap() {
                heard.push(news.borrow_and_update().0);
            }
        }
        let expected: Vec<_> = (1..=10).map(|step| step * 100).collect();
        assert_eq!(heard, expected);
    }

    #[test]
    fn the_window_always_hears_the_end() {
        let start = Instant::now();
        let (progress, news) = Progress::new(3, start);
        for done in 1..=3 {
            progress.tell(done, 3, start);
        }
        assert_eq!(*news.borrow(), (3, 3));
    }
}
