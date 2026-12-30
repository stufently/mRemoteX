//! Something of the person stands at a name that the script uses for itself.

use mrx_agent_setup::Goal;
use mrx_agent_setup::find::ScriptFound;
use mrx_agent_setup::write::{HookScript, Written};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn what_is_behind_our_names_stays() {
    let theirs = r#"cd "$HOME/theirs"; for x in *; do echo "$x: $(cat "$x")"; done"#;
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand
            .sh("agent claude '2.1.358 (Claude Code)'; agent opencode 'opencode v2.7.0'")
            .await;
        for (agent, make, expected) in [
            // Not a lock of ours, however old it is.
            (
                Agent::Claude,
                "ln -s ../theirs .mremotex/lock",
                Written::Busy,
            ),
            (
                Agent::Claude,
                "ln -s ../theirs .claude/settings.json.mremotex-new",
                Written::Done,
            ),
            (
                Agent::Claude,
                "ln -s ../theirs/file .claude/settings.json.mremotex-new",
                Written::Done,
            ),
            (
                Agent::Claude,
                "mv theirs .claude/settings.json.mremotex-new; ln -s .claude/settings.json.mremotex-new theirs",
                Written::Failed,
            ),
            (
                Agent::Claude,
                "ln -s ../theirs/file .mremotex/agent-status.sh.mremotex-new",
                Written::Done,
            ),
            (
                Agent::OpenCode,
                "ln -s ../theirs/file .mremotex/folders.mremotex-new",
                Written::Done,
            ),
            (
                Agent::OpenCode,
                "ln -s ../theirs/file .mremotex/folders",
                Written::Done,
            ),
        ] {
            stand
                .sh(&format!(
                    r#"cd "$HOME"; rm -rf .claude .config .mremotex theirs; mkdir .claude .mremotex theirs
                    echo '{{}}' >.claude/settings.json
                    for x in owner settings.json file; do echo "my $x" >theirs/$x; done
                    /usr/bin/touch -d '1 hour ago' theirs; {make}"#
                ))
                .await;
            let before = stand.sh(theirs).await;
            let step = stand.step(agent, Goal::SetUp).await;
            let written = stand.write(&[step], HookScript::Write).await;
            assert_eq!(stand.sh(theirs).await, before, "{shell} {make}");
            assert_eq!(written, [expected], "{shell} {make}");
        }

        // The link comes when we have looked at the old lock already.
        stand
            .sh(r#"cd "$HOME"; rm -rf .mremotex; mkdir -p .mremotex/lock
                /usr/bin/touch -d '1 hour ago' .mremotex/lock theirs
                cat >"$d/fake/mv" <<'END'
#!/bin/sh
case $1 in */lock) rm -rf "$1"; ln -s ../theirs "$1"; rm "$0" ;; esac
exec /usr/bin/mv "$@"
END
                chmod 755 "$d/fake/mv""#)
            .await;
        let before = stand.sh(theirs).await;
        let step = stand.step(Agent::Claude, Goal::SetUp).await;
        let written = stand.write(&[step], HookScript::Keep).await;
        assert_eq!(stand.sh(theirs).await, before, "{shell}");
        assert_eq!(written, [Written::Busy], "{shell}");

        // Our own folder leads to theirs.
        stand
            .sh(r#"cd "$HOME"; rm -rf .mremotex; ln -s theirs .mremotex"#)
            .await;
        let before = stand.sh(theirs).await;
        assert_eq!(stand.find().await.script, ScriptFound::Foreign, "{shell}");
        stand.write(&[], HookScript::Write).await;
        assert_eq!(stand.sh(theirs).await, before, "{shell}");
    }
}

/// Two changes within a second: the name with the date is taken.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_copy_never_replaces_another_one() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand
            .sh(r#"agent claude '2.1.358 (Claude Code)'; mkdir "$HOME/.claude""#)
            .await;
        stand
            .sh(r#"cat >"$d/fake/date" <<'END'
#!/bin/sh
case $1 in +%Y*) echo 20270101-000000 ;; *) exec /bin/date "$@" ;; esac
END
                chmod 755 "$d/fake/date""#)
            .await;
        for text in ["1", "2", "3"] {
            stand
                .sh(&format!(
                    r#"echo '{{"a": {text}}}' >"$HOME/.claude/settings.json""#
                ))
                .await;
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
        }
        let copies =
            r#"cd "$HOME/.claude"; for x in settings.json.*; do echo "$x"; cat "$x"; done"#;
        assert_eq!(
            stand.sh(copies).await,
            "settings.json.mremotex-20270101-000000\n{\"a\": 1}\n\
             settings.json.mremotex-20270101-000000-2\n{\"a\": 2}\n\
             settings.json.mremotex-20270101-000000-3\n{\"a\": 3}\n",
            "{shell}"
        );
    }
}
