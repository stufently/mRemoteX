//! Which finished turns of agents a person has seen.

use std::collections::HashSet;

use crate::tree::NodeId;

const MAX_SEEN: usize = 1000;
/// Nanoseconds since 1970, so that all have the same length.
const STAMP_DIGITS: usize = 19;

/// The last end of an agent that somebody has seen in this pane of tmux.
#[derive(Clone, PartialEq, Eq)]
pub struct SeenEnd {
    pub server: NodeId,
    /// Of the server of tmux.
    pub pid: u32,
    /// Of the server of tmux, in seconds since 1970.
    pub start: u64,
    pub pane: u32,
    /// The time of the end by the clock of the server, 19 digits.
    pub stamp: String,
}

/// One for each pane, the last one, and the oldest of too many goes.
pub(super) fn tidy(seen: &mut Vec<SeenEnd>) {
    seen.retain(|end| {
        end.stamp.len() == STAMP_DIGITS && end.stamp.bytes().all(|byte| byte.is_ascii_digit())
    });
    let mut panes = HashSet::new();
    seen.reverse();
    seen.retain(|end| panes.insert((end.server, end.pid, end.start, end.pane)));
    seen.truncate(MAX_SEEN);
    seen.reverse();
}
