//! What one client of tmux has on its screen right now.

use crate::mark::number;
use crate::{Mark, Script};

/// The session, window and pane of a client, and whether the pane shows its history. Two of them are
/// equal only if the keys of a person still go to the same place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Front(String);

/// Changes nothing.
pub fn script(mark: &Mark) -> Script {
    let n = mark.as_str();
    Script::new(
        mark,
        &format!(
            "tmux -u list-clients -F '{n}C#{{client_pid}}:#{{pid}}:#{{start_time}}:#{{session_id}}:\
             #{{window_id}}:#{{pane_id}}:#{{pane_in_mode}}' </dev/null"
        ),
    )
}

/// `client` is its process. None: it is gone, or nobody knows what it shows.
pub fn read(client: u32, mark: &Mark, stdout: &[u8]) -> Option<Front> {
    let text = String::from_utf8_lossy(stdout);
    mark.parts(&text)?.find_map(|part| {
        let (pid, front) = part
            .strip_prefix('C')?
            .strip_suffix('\n')?
            .split_once(':')?;
        let is_whole = front.split(':').count() == 6
            && front
                .split(':')
                .all(|field| field.ends_with(|c: char| c.is_ascii_digit()));
        (number(pid) == Some(client) && is_whole).then(|| Front(front.to_owned()))
    })
}
