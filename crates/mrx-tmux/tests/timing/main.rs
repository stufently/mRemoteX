//! When to poll, when to connect again and who is next. Time is only a number here.

mod queue;
mod random;
mod retry;
mod watch;

use std::time::{Duration, Instant};

use mrx_tmux::poll::{Found, Session};
use mrx_tmux::{SessionKey, Version};

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn session(id: u32) -> Session {
    Session {
        key: SessionKey {
            server_pid: 812,
            server_start: 1_798_300_000,
            id,
            created: 1_798_300_100,
        },
        name: "hunter2".to_owned(),
        attached: 0,
        windows: 1,
        destroy_unattached: false,
        panes: Vec::new(),
    }
}

fn found(ids: &[u32]) -> Found {
    Found {
        version: Version { major: 3, minor: 6 },
        sessions: ids.iter().copied().map(session).collect(),
        clients: None,
        exit_unattached: None,
        server_now: 1_798_300_200,
    }
}

/// Seconds after the beginning of a test.
struct Clock(Instant);

impl Clock {
    fn new() -> Self {
        Self(Instant::now())
    }

    fn at(&self, after: u64) -> Instant {
        self.0 + seconds(after)
    }
}
