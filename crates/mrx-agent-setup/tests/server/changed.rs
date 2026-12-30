//! Somebody else has written the file since a person has seen it.

use mrx_agent_setup::Goal;
use mrx_agent_setup::edit::plan;
use mrx_agent_setup::write::{HookScript, Written};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const CLAUDE: &str = "agent claude '2.1.358 (Claude Code)'";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_file_that_was_changed_since_then_stays() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(CLAUDE).await;
        let (changed, failed) = (Written::Changed, Written::Failed);
        for (before, meanwhile, expected) in [
            (
                "printf '{}' >settings.json",
                "printf '{ }' >settings.json",
                changed,
            ),
            ("printf '{}' >settings.json", "rm settings.json", changed),
            (
                "printf '{}' >settings.json",
                "ln -sf settings.json.other settings.json",
                changed,
            ),
            // The same text, but a new file would take it from the second name.
            (
                "printf '{}' >settings.json",
                "ln settings.json second",
                failed,
            ),
            // The same text, but in another file.
            (
                "echo '{}' >a; echo '{}' >b; ln -s a settings.json",
                "ln -sf b settings.json",
                changed,
            ),
            (":", "printf '{}' >settings.json", changed),
            (":", "ln -s /nowhere settings.json", changed),
        ] {
            let folder = r#"cd "$HOME/.claude""#;
            stand
                .sh(&format!(
                    r#"rm -rf "$HOME/.claude"; mkdir "$HOME/.claude"; {folder}; {before}"#
                ))
                .await;
            let step = stand.step(Agent::Claude, Goal::SetUp).await;
            stand.sh(&format!("{folder}; {meanwhile}")).await;
            let look = format!("{folder}; ls -l; cat settings.json 2>/dev/null || :");
            let now = stand.sh(&look).await;
            let written = stand.write(&[step], HookScript::Keep).await;
            assert_eq!(written, [expected], "{shell} {meanwhile}");
            assert_eq!(stand.sh(&look).await, now, "{shell} {meanwhile}");
        }
    }
}

/// The agent saves its settings while the script works: at the call number so and so of a tool, which
/// then does its work. `script` runs in the folder of the settings.
async fn meddle(stand: &Stand, tool: &str, call: u32, script: &str) {
    stand
        .sh(&format!(
            r#"echo {call} >"$d/calls-{tool}"; real=$(command -v {tool})
            cat >"$d/fake/{tool}" <<END
#!/bin/sh
read -r left <"$d/calls-{tool}"; echo \$((left - 1)) >"$d/calls-{tool}"
[ \$left != 1 ] || (cd "\$HOME/.claude"; {script})
exec "$real" "\$@"
END
            chmod 755 "$d/fake/{tool}""#
        ))
        .await;
}

const EMPTY: &str = r#"rm -rf "$HOME/.claude" "$d/fake"; mkdir "$HOME/.claude" "$d/fake""#;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_change_in_the_last_moment_is_not_lost() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(CLAUDE).await;
        for (before, tool, call) in [
            // After the copy that stays, and just before the change.
            ("printf '{}' >settings.json", "sync", 1),
            ("printf '{}' >settings.json", "sync", 2),
            (":", "sync", 1),
            // Later than our last look. A new file still takes no name from another one.
            (":", "mv", 1),
        ] {
            stand
                .sh(&format!(r#"{EMPTY}; cd "$HOME/.claude"; {before}"#))
                .await;
            let step = stand.step(Agent::Claude, Goal::SetUp).await;
            meddle(&stand, tool, call, "printf 9 >settings.json").await;
            let written = stand.write(&[step], HookScript::Keep).await;
            assert_eq!(
                written,
                [Written::Changed],
                "{shell} {before} {tool} {call}"
            );
            // And nothing of ours is left there.
            let now = r#"cd "$HOME/.claude"; ls -A; cat settings.json"#;
            let left = stand.sh(now).await;
            assert_eq!(left, "settings.json\n9", "{shell} {before} {tool} {call}");
        }
    }
}

/// The same when the whole file is ours and goes away.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_change_just_before_the_removal_is_not_lost() {
    let look = r#"cd "$HOME/.claude"; ls -A | sed 's/-[0-9].*/-DATE/'; cat settings.json* 2>/dev/null || :"#;
    let edit = "printf 9 >settings.json";
    // After the file was moved away the agent makes another one.
    let anew = "[ -e settings.json ] || printf 8 >settings.json";
    let both = "settings.json\nsettings.json.mremotex-DATE\n89";
    let ours = plan(Agent::Claude, None).unwrap().new.unwrap();
    let ours = format!("settings.json\n{}", std::str::from_utf8(&ours).unwrap());
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(CLAUDE).await;
        for (meddling, left) in [
            (&[("touch", 1, edit)][..], "settings.json\n9"),
            (
                &[("touch", 1, "rm settings.json; ln -s ../other settings.json")],
                "settings.json\n7",
            ),
            (&[("touch", 1, edit), ("cmp", 2, anew)], both),
            (&[("cmp", 2, anew)], "settings.json\n8"),
            (
                &[(
                    "cmp",
                    2,
                    "[ -e settings.json ] || ln -s nowhere settings.json",
                )],
                "settings.json\n",
            ),
            (&[("touch", 1, "rm settings.json")], ""),
            // The same text, but the person has put it behind a link.
            (
                &[(
                    "touch",
                    1,
                    "mv settings.json ../mine; ln -s ../mine settings.json",
                )],
                &ours,
            ),
        ] {
            stand
                .sh(&format!(r#"{EMPTY}; printf 7 >"$HOME/other""#))
                .await;
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
            let step = stand.step(Agent::Claude, Goal::Remove).await;
            for (tool, call, script) in meddling {
                meddle(&stand, tool, *call, script).await;
            }
            let written = stand.write(&[step], HookScript::Keep).await;
            assert_eq!(stand.sh(look).await, left, "{shell} {meddling:?}");
            assert_eq!(written, [Written::Changed], "{shell} {meddling:?}");
        }
        // A program that does not do its work leaves all as it was.
        for tool in ["date", "mv", "rm"] {
            stand.sh(EMPTY).await;
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
            let step = stand.step(Agent::Claude, Goal::Remove).await;
            stand
                .sh(&format!(
                    r#"real=$(command -v {tool}); cat >"$d/fake/{tool}" <<END
#!/bin/sh
case \$* in +%Y* | *settings.json*) exit 1 ;; esac
exec "$real" "\$@"
END
                    chmod 755 "$d/fake/{tool}""#
                ))
                .await;
            let written = stand.write(&[step], HookScript::Keep).await;
            assert_eq!(stand.sh(look).await, ours, "{shell} {tool}");
            assert_eq!(written, [Written::Failed], "{shell} {tool}");
        }
    }
}
