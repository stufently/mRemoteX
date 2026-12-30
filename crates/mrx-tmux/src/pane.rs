//! Brings a pane to the front.

use crate::mark::line;
use crate::trouble::{Trouble, trouble};
use crate::{Mark, Script, SessionKey};

/// Both numbers are of the last poll: a pane can move to another window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PaneTarget {
    pub window: u32,
    pub pane: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaneProblem {
    SessionGone,
    /// The session is there, but the pane is not in this window of it.
    PaneGone,
    /// tmux refused, or nobody knows what happened.
    Failed,
}

/// The parts of a command that makes the pane the active one. Everything has a check of its own,
/// so nothing happens in another session or for another pane.
pub(crate) struct Switch {
    /// The window, for `-t`. The session is in it: a window can be in several ones.
    pub window: String,
    /// For this window: true only in this very session, and with the pane.
    pub is_there: String,
    /// The same, if another pane of the window is active. `select-pane` can end the zoom of the
    /// window, so it runs only if there is something to do.
    pub is_behind: String,
    pub select_pane: String,
    pub select_window: String,
}

impl PaneTarget {
    /// Looks for the pane in the list of its window. With `-t` for a pane tmux also takes one
    /// that is in another window, and says that it is in this one.
    pub(crate) fn switch(self, key: &SessionKey) -> Switch {
        let Self { window, pane } = self;
        let condition = format!(
            "#{{&&:{},#{{==:#{{window_id}},@{window}}}}}",
            key.condition()
        );
        let has = |panes| format!("#{{&&:{condition},#{{m:*<%{pane}>*,#{{P:{panes}}}}}}}");
        let target = format!("{}:@{window}", key.target());
        Switch {
            is_there: has("<#{pane_id}>"),
            // The second text is for the active one.
            is_behind: has("<#{pane_id}>,"),
            select_pane: format!("select-pane -t {target}.%{pane}"),
            select_window: format!("select-window -t {target}"),
            window: target,
        }
    }
}

/// Shows the pane to all clients of the session.
pub fn script(key: &SessionKey, target: PaneTarget, mark: &Mark) -> Script {
    let n = mark.as_str();
    let (session, condition) = (key.target(), key.condition());
    let Switch {
        window,
        is_there,
        is_behind,
        select_pane,
        select_window,
    } = target.switch(key);
    let (errors_begin, errors_end) = (mark.errors_begin("R"), mark.errors_end());
    Script::new(
        mark,
        &format!(
            "{errors_begin}\n\
             tmux -u if-shell -F -t '{session}' '{condition}' 'display-message -p {n}SESSION' \\; \
             if-shell -F -t '{window}' '{is_behind}' '{select_pane}' \\; \
             if-shell -F -t '{window}' '{is_there}' \
             '{select_window} ; display-message -p {n}PANE' </dev/null\n\
             echo \"{n}R$?\"\n\
             {errors_end}"
        ),
    )
}

pub fn read(mark: &Mark, stdout: &[u8], stderr: &[u8]) -> Result<(), PaneProblem> {
    let text = String::from_utf8_lossy(stdout);
    let (mut has_session, mut has_pane, mut status) = (false, false, None);
    for part in mark.parts(&text).ok_or(PaneProblem::Failed)? {
        has_session |= part == "SESSION\n";
        has_pane |= part == "PANE\n";
        status = status.or(line(part, "R"));
    }
    let errors = String::from_utf8_lossy(stderr);
    match (status, mark.errors(&errors, "R").and_then(trouble)) {
        (Some("0"), _) if has_pane => Ok(()),
        (Some("0"), _) if has_session => Err(PaneProblem::PaneGone),
        (Some("0"), _) | (Some(_), Some(Trouble::Nothing)) => Err(PaneProblem::SessionGone),
        _ => Err(PaneProblem::Failed),
    }
}
