//! The text of a poll.

use crate::{Mark, Script};

const PANE: [&str; 16] = [
    "pid",
    "start_time",
    "session_id",
    "session_created",
    "session_attached",
    "window_id",
    "pane_id",
    "pane_dead",
    "pane_tty",
    "=64:pane_current_command",
    // Since tmux 3.9. The others leave them empty.
    "=16:pane_program_state",
    "=32:pane_program_kind",
    "=32:pane_program_name",
    "=300:pane_program_message",
    "destroy-unattached",
    "session_name",
];
const CLIENT: [&str; 6] = [
    "pid",
    "start_time",
    "client_pid",
    "session_id",
    "window_id",
    "pane_id",
];

/// A: the status that a hook has left on a pane, and what is true of its process now: the state,
/// the terminal and the start. Q: a pane where node runs qwen.
///
/// Anybody can set the option. Only what a hook can write is printed, so nothing in it can look
/// like another part of the answer. The shell does all of it alone: a process more for each pane
/// would take longer than everything else.
const STATUS: &str = r#"last() {
l=
{ while IFS= read -r x || [ -n "$x" ]; do l=$x; done </proc/$1/stat; } 2>/dev/null
l=${l##*') '}
}
tmux -u list-panes -a -F '#{pane_id}:#{?#{==:#{pane_current_command},node},#{pane_pid},}:#{=400:@mremotex_status}' </dev/null 2>/dev/null | {
LC_ALL=C; export LC_ALL
while IFS=: read -r d q v t a s k p b r; do
d=${d#%}
case $d in ''|*[!0-9]*) continue;; esac
case $q in
''|*[!0-9]*) ;;
*)
last "$q"; set -- $l
case $6 in
''|*[!0-9]*) ;;
*)
x=
{ IFS= read -r x </proc/$6/cmdline; } 2>/dev/null
case $x in
*qwen*) { tr '\0' '\n' </proc/$6/cmdline; } 2>/dev/null | {
read -r x; IFS= read -r x
case $x in qwen|*/qwen) echo "MARKQ$d";; esac
};;
esac;;
esac;;
esac
case $p in ''|*[!0-9]*|???????????*) continue;; esac
case $v:$t:$a:$s:$k:$b in *[!0-9a-z:]*) continue;; esac
[ -z "$r" ] || continue
last "$p"; set -- $l
echo "MARKA$d:$v:$t:$a:$s:$k:$p:$b:$1:$5:${20}"
done
}"#;

/// Asks for all sessions. It never starts tmux.
pub fn script(mark: &Mark) -> Script {
    let n = mark.as_str();
    let format = |names: &[&str]| {
        let fields: Vec<_> = names.iter().map(|name| format!("#{{{name}}}")).collect();
        fields.join(n)
    };
    let (pane, client) = (format(&PANE), format(&CLIENT));
    let status = STATUS.replace("MARK", n);
    let [panes_errors, clients_errors, exit_errors] =
        ["P", "C", "X"].map(|kind| mark.errors_begin(kind));
    Script::new(
        mark,
        &format!(
            "echo \"{n}V$(tmux -V </dev/null)\"\n\
             {panes_errors}\n\
             tmux -u list-panes -a -F '{n}<{pane}{n}>' </dev/null\n\
             echo \"{n}P$?\"\n\
             {clients_errors}\n\
             tmux -u list-clients -F '{n}[{client}{n}]' </dev/null\n\
             echo \"{n}C$?\"\n\
             {exit_errors}\n\
             echo \"{n}X$(tmux -u show-options -s -v exit-unattached </dev/null)\"\n\
             {status}\n\
             echo \"{n}T$(date +%s)\""
        ),
    )
}
