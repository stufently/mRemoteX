//! Reads what is on the screen of a pane, and presses a key there for a person.

mod who;

use mrx_agent::dialog::Region;
use sha2::{Digest as _, Sha256};

use crate::mark::line;
use crate::script::LAST;
use crate::{Mark, Script};
pub use who::Who;

/// A pane of one start of tmux, whatever session and window it is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pane {
    pub server_pid: u32,
    /// Seconds since 1970, by the clock of the server.
    pub server_start: u64,
    pub pane: u32,
}

/// What is in the pane.
pub struct Look {
    pub who: Who,
    /// The server can tell whether its screen is still the same.
    pub can_compare: bool,
    /// All lines of the pane. Never in a log.
    pub screen: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pressed {
    Sent,
    /// It is another question by now, or nobody can answer there at the moment. Nothing was sent.
    Changed,
    /// Nobody knows what happened.
    Failed,
}

/// What can make a key go to another place than this dialog: the pane is dead, scrolled, tied to
/// other panes or takes no keys.
const GUARDS: [&str; 4] = [
    "pane_dead",
    "pane_in_mode",
    "pane_synchronized",
    "pane_input_off",
];
/// Who asks. The state and the kind are empty before tmux 3.9.
const WHO: [&str; 7] = [
    "pid",
    "start_time",
    "pane_id",
    "pane_pid",
    "=16:pane_program_state",
    "=32:pane_program_kind",
    "=100:@mremotex_status",
];

/// In one call of tmux, so that the state and the screen belong together. Afterwards `w` tells who is
/// there: the values of `WHO`, the process in the foreground with its start, and the start of the
/// process that the hook has named. It is empty if it has anything that no hook writes. `g` has the
/// guards, `s` the screen.
const LOOK: &str = r#"LC_ALL=C; export LC_ALL
z='
'
s=$(tmux -u display-message -p -t 'PANE' 'FORMAT' \; capture-pane -p -t 'PANE' </dev/null 2>/dev/null)
w=${s%%"$z"*} g=
case $s in *"$z"*) s=${s#*"$z"};; *) s=;; esac
case $w in *[!0-9a-z:%]*) w=;; esac
set -f
IFS=:; set -- $w; unset IFS
g=$1:$2:$3:$4
w=${w#*:*:*:*:}
q=$8 p=${16}
last "$q"; set -- $l
q=$6
last "$q"; set -- $l
w=$w/$q:${20}/
last "$p"; set -- $l
case $1 in ''|[ZXx]) ;; *) w=$w${20};; esac"#;

/// The line of Qwen that changes all the time, see `Region::has_spinner`.
const NO_SPINNER: &str =
    r#"s=$(printf '%s\n' "$s" | sed '$s/^  [^ ]* Waiting for user confirmation\.\.\.$//')"#;

impl Pane {
    fn target(&self) -> String {
        format!("%{}", self.pane)
    }

    fn look(&self) -> String {
        let format = GUARDS.iter().chain(&WHO);
        let format: Vec<_> = format.map(|name| format!("#{{{name}}}")).collect();
        let look = LOOK.replace("PANE", &self.target());
        format!("{LAST}\n{}", look.replace("FORMAT", &format.join(":")))
    }
}

/// Changes nothing.
pub fn script(pane: &Pane, mark: &Mark) -> Script {
    let n = mark.as_str();
    let look = pane.look();
    Script::new(
        mark,
        &format!(
            "{look}\n\
             echo \"{n}W$w\"\n\
             {{ command -v sha256sum || command -v shasum; }} >/dev/null 2>&1 && echo {n}K\n\
             printf '%s\\n' {n}S \"$s\""
        ),
    )
}

/// None: the pane is gone, or nobody knows what is there.
pub fn read(pane: &Pane, mark: &Mark, stdout: &[u8]) -> Option<Look> {
    let text = String::from_utf8_lossy(stdout);
    let (mut who, mut can_compare, mut screen) = (None, false, None);
    for part in mark.parts(&text)? {
        who = who.or_else(|| Who::read(line(part, "W")?, pane));
        can_compare |= part == "K\n";
        screen = screen.or(part.strip_prefix("S\n"));
    }
    Some(Look {
        who: who?,
        can_compare,
        screen: screen?.to_owned(),
    })
}

/// Presses one digit, and only if the same agent still shows the same dialog. All of this is checked
/// on the server, right before the key. What the server has written does not go back to it: of the
/// dialog only a digest and the number of its lines.
pub fn press(pane: &Pane, who: &Who, region: &Region, digit: u8, mark: &Mark) -> Option<Script> {
    if !(1..=9).contains(&digit) {
        return None;
    }
    let (n, target, look) = (mark.as_str(), pane.target(), pane.look());
    let spinner = if region.has_spinner { NO_SPINNER } else { ":" };
    let lines = region.text.split('\n').count();
    let digest = Sha256::digest(format!("{}\n", region.text));
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let (who, condition) = (who.as_str(), who.condition());
    Some(Script::new(
        mark,
        &format!(
            "{look}\n\
             {spinner}\n\
             d=$(printf '%s\\n' \"$s\" | tail -n {lines} | \
             {{ sha256sum || shasum -a 256; }} 2>/dev/null)\n\
             if [ \"$w\" = '{who}' ] && [ \"$g\" = 0:0:0:0 ] && [ \"${{d%% *}}\" = {digest} ]; then\n\
             tmux -u if-shell -F -t '{target}' '{condition}' \
             'send-keys -t {target} -l {digit} ; display-message -p {n}SENT' \
             'display-message -p {n}CHANGED' </dev/null\n\
             echo \"{n}R$?\"\n\
             else echo {n}CHANGED; fi"
        ),
    ))
}

pub fn pressed(mark: &Mark, stdout: &[u8]) -> Pressed {
    let text = String::from_utf8_lossy(stdout);
    let parts: Vec<_> = mark.parts(&text).into_iter().flatten().collect();
    let has = |expected: &str| parts.contains(&expected);
    match (has("SENT\n"), has("CHANGED\n")) {
        (true, false) if has("R0\n") => Pressed::Sent,
        (false, true) => Pressed::Changed,
        _ => Pressed::Failed,
    }
}
