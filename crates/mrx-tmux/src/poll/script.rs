//! The text of a poll.

use super::status::SHELLS;
use crate::{Mark, Script};

const PANE: [&str; 19] = [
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
    "window_index",
    "pane_index",
    "=64:window_name",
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
/// the terminal and the start. F: the agent that a shell or node in the foreground has started, by
/// its command. tmux only sees the first process of the group in the foreground. An agent that was
/// stopped or put into the background has a group of its own and does not count.
///
/// A kernel without the list of children in `/proc` gives no F for a shell. Of a pane no more than
/// 16 processes are looked at, and only down to the third generation.
///
/// The words of a command have nothing between them for the shell. A path at the beginning is still
/// sure if it is a file and no other name there goes on after it; only otherwise `tr` tells.
///
/// Anybody can set the option. Only what a hook can write is printed, and of a command only the
/// name of an agent, so nothing can look like another part of the answer, and no prompt gets into
/// it. The shell does nearly all of it alone: a process more for each pane would take longer than
/// everything else.
const STATUS: &str = r#"z='
'
last() {
l=
{ while IFS= read -r x || [ -n "$x" ]; do l=$x; done </proc/$1/stat; } 2>/dev/null
m=${l%') '*}; m=${m#*'('}
l=${l##*') '}
}
words() {
y=$(tr '\0' '\n' 2>/dev/null </proc/$1/cmdline)
x=${y%%"$z"*}
case ${x##*/} in node) y=${y#*"$z"}; x=${y%%"$z"*};; esac
case ${x##*/} in claude|codex|agy|qwen|opencode|opencode2) f=${x##*/};; esac
}
name() {
case $2 in
claude|codex|agy|qwen|opencode|opencode2|node|*MainThread) ;;
*) return;;
esac
x=
{ IFS= read -r x </proc/$1/cmdline; } 2>/dev/null
case $x in *claude*|*codex*|*agy*|*qwen*|*opencode*) ;; *) return;; esac
case $2 in
node|*MainThread)
case $x in
/*) y=${x%%/node*}/node; [ -f "$y" ] && x=${x#"$y"} || x=;;
*) x=${x#node};;
esac;;
*) case $x in "$2"*) f=$2; return;; esac;;
esac
for j in claude codex agy qwen opencode opencode2; do
y=${x%%/"$j"*}/$j
[ -f "$y" ] || continue
[ "$x" != "$y" ] || { f=$j; return; }
j="$j $1"
set -- "$y"?*
[ -e "$1" ] || { f=${j% *}; return; }
set -- "${j#* }"
break
done
words "$1"
}
find() {
f= g=$1 e=$1 n=0
[ "$2" != node ] || name "$g" node
for i in 1 2 3; do
w=
for c in $e; do
y=
{ read -r y </proc/$c/task/$c/children; } 2>/dev/null
for c in $y; do
[ -z "$f" ] && [ $n -lt 16 ] || return
n=$((n+1))
last "$c"; set -- $l
[ "$3" = "$g" ] || continue
case $1 in [ZXx]) continue;; esac
name "$c" "$m"
w="$w $c"
done
done
e=$w
[ -z "$f" ] && [ -n "$e" ] || return
done
}
tmux -u list-panes -a -F '#{pane_id}:#{?#{m:* #{pane_current_command} *, SHELLS },#{pane_pid},}#{?#{==:#{pane_current_command},node},n#{pane_pid},}:#{=400:@mremotex_status}' </dev/null 2>/dev/null | {
LC_ALL=C; export LC_ALL
while IFS=: read -r d q v t a s k p b r; do
d=${d#%}
case $d in ''|*[!0-9]*) continue;; esac
o=
case $q in n*) q=${q#n}; o=node;; esac
case $q in
''|*[!0-9]*) ;;
*)
last "$q"; set -- $l
case $6 in
''|*[!0-9]*) ;;
*) find "$6" "$o"; [ -z "$f" ] || echo "MARKF$d:$f";;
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
    let status = STATUS
        .replace("SHELLS", &SHELLS.join(" "))
        .replace("MARK", n);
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
