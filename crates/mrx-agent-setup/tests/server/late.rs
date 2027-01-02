//! Somebody edits our script while it is replaced or removed.

use super::interrupted::{CHANGE, MINE, OLD, REMOVE_FILE, prepare};
use super::stand::SHELLS;

/// Runs the script again and again, with an edit just before another call each time: `edit` of the fake
/// tools adds a line to the script, or makes a new one if it is not there. Prints how often that was.
const LATE: &str = r#"cd "$HOME/.claude"; file=settings.json hook=$HOME/.mremotex/agent-status.sh
path=$PATH clean=/opt/gnu:/usr/bin:/bin
bad() { echo "call $stop: $1" >&2; exit 1; }
echo edit >"$d/how"; stop=0 edits=0
while :; do
  stop=$((stop + 1)) PATH=$clean
  rm -rf "$HOME/.mremotex" "$HOME/.claude/"*; rm -f "$d/stopped" "$d/edited"
  [ ! -e "$d/old" ] || cp -p "$d/old" $file
  mkdir -m 700 "$HOME/.mremotex"; cp -p "$d/mine" "$hook"
  echo 0 >"$d/count"; echo $stop >"$d/stop"
  PATH=$path; { SHELL_OF_TEST <"$d/script" >"$d/said"; } 2>/dev/null || :
  PATH=$clean
  [ -e "$d/stopped" ] || break
  if [ -e "$d/edited" ]; then
    edits=$((edits + 1))
    cat "$hook" "$hook".mremotex-2* 2>/dev/null | grep -qx late || bad 'the edit is lost'
  fi
  [ ! -e "$hook.mremotex-new" ] || bad 'something is left'
done
echo $edits"#;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn an_edit_of_the_script_is_never_lost() {
    let mut all = tokio::task::JoinSet::new();
    // Also one that nobody had changed until then. The order of the programs is the same in each shell.
    for (shell, case, edit) in [
        (SHELLS[0], CHANGE, OLD),
        (SHELLS[0], REMOVE_FILE, MINE),
        (SHELLS[0], REMOVE_FILE, ""),
        (SHELLS[1], CHANGE, OLD),
        (SHELLS[2], REMOVE_FILE, MINE),
    ] {
        all.spawn(async move {
            let stand = prepare(shell, case, Some(edit)).await;
            let edits = stand.sh(&LATE.replace("SHELL_OF_TEST", shell)).await;
            let edits: u32 = edits.trim_end().parse().unwrap_or(0);
            assert!(edits > 20, "{shell} {case:?} {edit}: {edits}");
        });
    }
    all.join_all().await;
}
