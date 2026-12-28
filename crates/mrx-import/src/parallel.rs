//! Long work on all processors but one, which can be stopped.

use std::num::NonZero;
use std::panic::resume_unwind;
use std::sync::Mutex;
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
#[error("cancelled")]
pub struct Cancelled;

#[derive(Default)]
struct Progress {
    begun: usize,
    done: usize,
    is_cancelled: bool,
}

/// One processor stays free for the window and for the programs that talk to it, such as a screen
/// reader. If there is only one, a single thread shares it with them.
fn threads(processors: usize) -> usize {
    processors.saturating_sub(1).max(1)
}

/// The results of `work` for 0 to `count`, in this order. `go_on` hears how many are done,
/// never twice at a time and from any thread; false stops the work. What was begun then is
/// still finished, but no thread is left when this returns.
pub(crate) fn in_parallel<T: Send>(
    count: usize,
    go_on: &(dyn Fn(usize, usize) -> bool + Sync),
    work: impl Fn(usize) -> T + Sync,
) -> Result<Vec<T>, Cancelled> {
    if !go_on(0, count) {
        return Err(Cancelled);
    }
    let progress = Mutex::new(Progress::default());
    // None: there is nothing left to do. A lock is poisoned if `go_on` has panicked.
    let next = || {
        let mut progress = progress.lock().ok()?;
        let number = progress.begun;
        progress.begun += 1;
        (number < count && !progress.is_cancelled).then_some(number)
    };
    let is_wanted = || {
        let Ok(mut progress) = progress.lock() else {
            return false;
        };
        if !progress.is_cancelled {
            progress.done += 1;
            progress.is_cancelled = !go_on(progress.done, count);
        }
        !progress.is_cancelled
    };
    let work_on = || {
        let mut results = Vec::new();
        while let Some(number) = next() {
            let result = work(number);
            if !is_wanted() {
                break;
            }
            results.push((number, result));
        }
        results
    };
    let threads = threads(thread::available_parallelism().map_or(1, NonZero::get));
    let mut results = thread::scope(|scope| {
        // This thread works, too, also if the system gives no others.
        let others = (1..threads.min(count))
            .filter_map(|_| thread::Builder::new().spawn_scoped(scope, work_on).ok());
        let others: Vec<_> = others.collect();
        let mut results = work_on();
        for other in others {
            results.extend(other.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        results
    });
    if results.len() < count {
        return Err(Cancelled);
    }
    results.sort_unstable_by_key(|(number, _)| *number);
    Ok(results.into_iter().map(|(_, result)| result).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_processor_stays_free_if_there_are_more() {
        let of = [1, 2, 3, 4, 8].map(threads);
        assert_eq!(of, [1, 1, 2, 3, 7]);
    }
}
