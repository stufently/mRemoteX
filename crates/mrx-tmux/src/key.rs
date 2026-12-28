//! Which session is meant.

/// What no other session of a server has. The number of a session alone begins again at 0
/// with each start of tmux, and a name can be given to another one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SessionKey {
    pub server_pid: u32,
    /// Seconds since 1970, by the clock of the server.
    pub server_start: u64,
    /// Without the "$" that tmux writes before it.
    pub id: u32,
    pub created: u64,
}

impl SessionKey {
    /// For `-t`. Never a name: tmux would take "$0" as a number and "foo" as a prefix.
    pub(crate) fn target(&self) -> String {
        format!("${}", self.id)
    }

    /// A format of tmux that is true only for this very session.
    pub(crate) fn condition(&self) -> String {
        let Self {
            server_pid,
            server_start,
            id,
            created,
        } = self;
        format!(
            "#{{&&:#{{==:#{{session_id}},${id}}},\
             #{{&&:#{{==:#{{pid}},{server_pid}}},\
             #{{&&:#{{==:#{{start_time}},{server_start}}},\
             #{{==:#{{session_created}},{created}}}}}}}}}"
        )
    }
}
