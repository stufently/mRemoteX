//! The writing ends in the middle: at every program that it calls, and on a full disk.

use mrx_agent::hook::script::TEXT;
use mrx_agent_setup::Goal;
use mrx_agent_setup::write::{HookScript, Written, script};
use mrx_core::Agent;
use mrx_tmux::quote;

use super::stand::{SHELLS, Stand, mark};

/// In front of every tool: counts the calls, and at the call number `$d/stop` the shell of the
/// script is killed before or after the tool, or the tool fails.
const FAKES: &str = r#"for tool in cat chmod cmp cp date head id ls mkdir mv readlink rm rmdir sync touch; do
  real=$(command -v $tool)
  cat >"$d/fake/$tool" <<END
#!/bin/sh
read -r count <"$d/count"; read -r stop <"$d/stop"; read -r how <"$d/how"; read -r pid <"$d/pid"
count=\$((count + 1)); echo \$count >"$d/count"
[ \$count = \$stop ] || exec "$real" "\$@"
: >"$d/stopped"
case \$how in
before) kill -9 \$pid ;;
after) "$real" "\$@"; kill -9 \$pid ;;
edit) { echo late >>"\$HOME/.mremotex/agent-status.sh"; } 2>/dev/null && echo x >>"$d/edited"; exec "$real" "\$@" ;;
esac
exit 1
END
  chmod 755 "$d/fake/$tool"
done"#;

/// Runs the script again and again, on the server itself, until it does not get to the call. In
/// `$d` are the files as they were and as they have to be, if there are any, and `mine`: our script
/// that somebody has changed.
const LOOP: &str = r#"cd "$HOME/.claude"; file=settings.json hook=$HOME/.mremotex/agent-status.sh
path=$PATH clean=/opt/gnu:/usr/bin:/bin
bad() { echo "call $stop: $1" >&2; exit 1; }
mine() {
  [ -e "$d/mine" ] || return 0
  for copy in "$hook" "$hook".mremotex-2*; do ! cmp -s "$copy" "$d/mine" || return 0; done
  return 1
}
is() { if [ -e "$d/$1" ]; then cmp -s $file "$d/$1"; else [ ! -e $file ]; fi; }
echo HOW >"$d/how"; stop=0
while :; do
  stop=$((stop + 1)) PATH=$clean
  rm -rf "$HOME/.mremotex" "$HOME/.claude/"*; rm -f "$d/stopped"
  [ ! -e "$d/old" ] || cp -p "$d/old" $file
  first=$d/hook; [ ! -e "$d/mine" ] || first=$d/mine
  [ ENTRIES = new ] && [ ! -e "$d/mine" ] || { mkdir -m 700 "$HOME/.mremotex"; cp -p "$first" "$hook"; }
  echo 0 >"$d/count"; echo $stop >"$d/stop"
  PATH=$path; { SHELL_OF_TEST <"$d/script" >"$d/said"; } 2>/dev/null || :
  PATH=$clean
  [ -e "$d/stopped" ] || break
  if is old; then now=old; elif is new; then now=new; else bad 'a broken file'; fi
  [ ! -e $file ] || [ "$(stat -c %a $file)" = RIGHTS ] || bad 'other rights'
  ! grep -q W0:DONE "$d/said" || [ $now = new ] || bad 'a lie'
  for copy in $file.mremotex-2*; do
    [ ! -e "$copy" ] || cmp -s "$copy" "$d/old" || bad 'a broken copy'
  done
  mine || bad 'the script of a person is lost'
  [ ! -e "$hook" ] || cmp -s "$hook" "$d/hook" || cmp -s "$hook" "$d/mine" || bad 'a broken script'
  [ HOW != fail ] || [ ENTRIES = old ] || [ ! -e "$d/mine" ] || [ -e "$hook" ] || bad 'no script'
  [ $now != ENTRIES ] || [ -e "$hook" ] || bad 'entries without a script'
  # A minute later it goes through, and nothing is left behind.
  [ $now = new ] || {
    [ ! -e "$HOME/.mremotex/lock" ] || touch -d '2 minutes ago' "$HOME/.mremotex/lock"
    echo 0 >"$d/stop"
    SHELL_OF_TEST <"$d/script" >"$d/said"
    grep -q W0:DONE "$d/said" && is new && mine || bad 'not again'
    [ ENTRIES = old ] || cmp -s "$hook" "$d/hook" || bad 'not the new script'
    [ ! -e "$hook.mremotex-new" ] && [ ! -e $file.mremotex-new ] && [ ! -e "$HOME/.mremotex/lock" ] || bad 'something is left'
  }
done
echo $stop"#;

/// The settings as they are before, if there are any, and what is done with them.
pub type Case = (Option<&'static str>, Goal);
pub const CHANGE: Case = (Some(r#"{"key": "hunter2"}"#), Goal::SetUp);
const CREATE: Case = (None, Goal::SetUp);
const REMOVE: Case = (Some(r#"{"key": "hunter2"}"#), Goal::Remove);
/// The whole file is ours.
pub const REMOVE_FILE: Case = (None, Goal::Remove);
/// What somebody has done with our script, for sed: an older one, and one of this version.
pub const OLD: &str = "1s/revision [0-9]*/revision 0/; $a # mine";
pub const MINE: &str = "$a # mine";

/// `$d/script` is the text for this change, and all tools count. `edit` is for sed: somebody has
/// changed our script so before, also if the goal is to set up.
pub async fn prepare(shell: &'static str, (before, goal): Case, edit: Option<&str>) -> Stand {
    let stand = Stand::new(shell).await.with_quick_tools();
    stand
        .sh(r#"agent claude '2.1.358 (Claude Code)'; mkdir "$HOME/.claude""#)
        .await;
    if let Some(before) = before {
        let file = r#""$HOME/.claude/settings.json""#;
        stand
            .sh(&format!("printf '%s' '{before}' >{file}; chmod 640 {file}"))
            .await;
    }
    let keep = |name| {
        format!(
            r#"cd "$HOME/.claude"; [ ! -e settings.json ] || cp -p settings.json "$d/{name}"
            [ ! -e ../.mremotex/agent-status.sh ] || cp -p ../.mremotex/agent-status.sh "$d/hook""#
        )
    };
    let hook = match goal {
        Goal::SetUp => HookScript::Write,
        Goal::Remove => {
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
            HookScript::Remove
        }
    };
    if let Some(edit) = edit {
        let script = quote::sh(TEXT);
        stand
            .sh(&format!(
                r#"mkdir -p -m 700 "$HOME/.mremotex"; cd "$HOME/.mremotex"; printf '%s' {script} >agent-status.sh
                chmod 700 agent-status.sh; sed -i '{edit}' agent-status.sh; cp -p agent-status.sh "$d/mine""#
            ))
            .await;
    }
    stand.sh(&keep("old")).await;
    let steps = [stand.step(Agent::Claude, goal).await];
    let text = script(&steps, hook, &[], &mark()).stdin;
    let text = String::from_utf8(text).unwrap();
    assert_eq!(stand.write(&steps, hook).await, [Written::Done]);
    stand.sh(&keep("new")).await;
    stand
        .sh(&format!(
            r#"echo 'd=${{HOME%/*}}; echo $$ >"$d/pid"' >"$d/script"
cat >>"$d/script" <<'END OF THE SCRIPT'
{text}END OF THE SCRIPT
{FAKES}"#
        ))
        .await;
    stand
}

async fn interrupt(shell: &'static str, how: &str, case: Case, edit: Option<&str>) {
    let stand = prepare(shell, case, edit).await;
    let (before, goal) = case;
    let entries = if goal == Goal::SetUp { "new" } else { "old" };
    let rights = if before.is_some() { "640" } else { "600" };
    let text = LOOP
        .replace("SHELL_OF_TEST", shell)
        .replace("HOW", how)
        .replace("ENTRIES", entries)
        .replace("RIGHTS", rights);
    let calls = stand.sh(&text).await;
    // It has really stopped everywhere.
    let calls: u32 = calls.trim_end().parse().unwrap_or(0);
    assert!(calls > 20, "{shell} {how} {goal:?}: {calls}");
}

/// A stop after a program is the stop before the next one, but for what the shell does between them.
/// What fails is for each shell to see: here they could differ. Some seconds: hundreds of whole writes,
/// each with some dozens of programs.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_write_that_ends_anywhere_leaves_whole_files() {
    let mut all = tokio::task::JoinSet::new();
    for how in ["before", "fail"] {
        for (case, edit) in [
            (CHANGE, None),
            (CHANGE, Some(OLD)),
            (REMOVE_FILE, None),
            (REMOVE_FILE, Some(MINE)),
            (CREATE, None),
            (REMOVE, None),
        ] {
            all.spawn(interrupt("dash", how, case, edit));
        }
    }
    for (case, edit) in [(CHANGE, OLD), (REMOVE_FILE, MINE)] {
        all.spawn(interrupt("dash", "after", case, Some(edit)));
        for shell in &SHELLS[1..] {
            all.spawn(interrupt(shell, "fail", case, Some(edit)));
        }
    }
    all.join_all().await;
}

/// The disk has room for 16 blocks. The new text needs one more than the old one.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_full_disk_leaves_the_old_file() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand
            .sh(r#"agent claude '2.1.358 (Claude Code)'; s=/small/${d##*-}; rm -rf "$s"; mkdir "$s"; ln -s "$s" "$HOME/.claude"
                { printf '{"a": "'; head -c 11000 /dev/zero | tr '\0' x; printf '"}'; } >"$d/was""#)
            .await;
        let mut seen = Vec::new();
        for blocks in 0..=9 {
            // Another shell could take the room meanwhile, so they come one after the other.
            stand
                .sh(&format!(
                    r#"cd "$HOME/.claude"; rm -rf ./*; cp "$d/was" settings.json
                    dd if=/dev/zero of=big bs=4096 count=64 2>/dev/null || :
                    truncate -s $(($(stat -c %s big) / 4096 * 4096 - {blocks} * 4096)) big"#
                ))
                .await;
            let step = stand.step(Agent::Claude, Goal::SetUp).await;
            let written = stand.write(&[step], HookScript::Keep).await[0];
            let look = r#"cd "$HOME/.claude"; ls | wc -l; cmp settings.json "$d/was" >/dev/null && echo old || tail -c 3 settings.json"#;
            let look = stand.sh(look).await;
            match written {
                Written::Done => assert_eq!(look, "3\n }}", "{shell} {blocks}"),
                other => assert_eq!(
                    (other, look.as_str()),
                    (Written::Failed, "2\nold\n"),
                    "{shell} {blocks}"
                ),
            }
            seen.push(written);
        }
        stand.sh(r#"rm -rf "$HOME/.claude/"*"#).await;
        assert!(
            seen.is_sorted_by_key(|written| *written == Written::Done),
            "{seen:?}"
        );
        assert_eq!(
            (seen[0], seen[9]),
            (Written::Failed, Written::Done),
            "{shell}"
        );
    }
}
