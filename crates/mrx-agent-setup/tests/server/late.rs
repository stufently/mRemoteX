//! Somebody edits our script while it is replaced or removed.

use super::interrupted::{CHANGE, MINE, OLD, REMOVE_FILE, prepare};
use super::stand::SHELLS;

/// Runs the script again and again, with an edit just before another call each time: `edit` of the fake
/// tools adds a line to the script, or makes a new one if it is not there.
const LATE: &str = r#"cd "$HOME/.claude"; file=settings.json hook=$HOME/.mremotex/agent-status.sh
path=$PATH clean=/usr/bin:/bin
bad() { echo "call $stop: $1" >&2; exit 1; }
echo edit >"$d/how"; stop=0
while :; do
  stop=$((stop + 1)) PATH=$clean
  rm -rf "$HOME/.mremotex" "$HOME/.claude/"*; rm -f "$d/stopped" "$d/edited"
  [ ! -e "$d/old" ] || cp -p "$d/old" $file
  mkdir -m 700 "$HOME/.mremotex"; cp -p "$d/mine" "$hook"
  echo 0 >"$d/count"; echo $stop >"$d/stop"
  PATH=$path; { SHELL_OF_TEST <"$d/script" >"$d/said"; } 2>/dev/null || :
  PATH=$clean
  [ -e "$d/stopped" ] || break
  [ ! -e "$d/edited" ] || cat "$hook" "$hook".mremotex-2* 2>/dev/null | grep -qx late ||
    bad 'the edit is lost'
  [ ! -e "$hook.mremotex-new" ] || bad 'something is left'
done
echo $stop"#;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn an_edit_of_the_script_is_never_lost() {
    let mut all = tokio::task::JoinSet::new();
    for shell in SHELLS {
        // Also one that nobody had changed until then.
        for (case, edit) in [(CHANGE, OLD), (REMOVE_FILE, MINE), (REMOVE_FILE, "")] {
            all.spawn(async move {
                let stand = prepare(shell, case, Some(edit)).await;
                let calls = stand.sh(&LATE.replace("SHELL_OF_TEST", shell)).await;
                let calls: u32 = calls.trim_end().parse().unwrap_or(0);
                assert!(calls > 20, "{shell} {case:?} {edit}: {calls}");
            });
        }
    }
    all.join_all().await;
}
