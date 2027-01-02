//! What one client of tmux has on its screen right now.

use std::fmt;

use crate::mark::number;
use crate::{Mark, Script};

/// The session, window and pane of a client, whether the pane shows its history and the name of its
/// program. Two of them are equal only if the keys of a person still go to the same place.
#[derive(Clone, PartialEq, Eq)]
pub struct Front(String);

/// Without the name of the program.
impl fmt::Debug for Front {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Front")
    }
}

/// Changes nothing.
pub fn script(mark: &Mark) -> Script {
    let n = mark.as_str();
    Script::new(
        mark,
        &format!(
            "tmux -u list-clients -F '{n}C#{{client_pid}}:#{{pid}}:#{{start_time}}:#{{session_id}}:\
             #{{window_id}}:#{{pane_id}}:#{{pane_in_mode}}:#{{pane_synchronized}}:\
             #{{pane_current_command}}' </dev/null"
        ),
    )
}

/// `client` is its process. None: it is gone, nobody knows what it shows, or its keys go to several
/// panes at once.
pub fn read(client: u32, mark: &Mark, stdout: &[u8]) -> Option<Front> {
    let text = String::from_utf8_lossy(stdout);
    mark.parts(&text)?.find_map(|part| {
        let (pid, front) = part
            .strip_prefix('C')?
            .strip_suffix('\n')?
            .split_once(':')?;
        // The name of a program can have colons, and it can be empty.
        let mut fields = front.splitn(8, ':');
        let has_ids = fields
            .by_ref()
            .take(6)
            .all(|id| id.ends_with(|c: char| c.is_ascii_digit()));
        // An older tmux would leave it empty.
        let is_alone = matches!(fields.next(), Some("" | "0"));
        let is_whole = has_ids && is_alone && fields.next().is_some();
        (number(pid) == Some(client) && is_whole).then(|| Front(front.to_owned()))
    })
}
