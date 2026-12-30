//! Somebody else has written the file since a person has seen it.

use mrx_agent_setup::Goal;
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

/// The agent saves its settings while the script works: at the call number so and so of a tool.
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
                .sh(&format!(
                    r#"rm -rf "$HOME/.claude" "$d/fake"; mkdir "$HOME/.claude" "$d/fake"; cd "$HOME/.claude"; {before}
                    echo {call} >"$d/calls"; real=$(command -v {tool})
                    cat >"$d/fake/{tool}" <<END
#!/bin/sh
read -r left <"$d/calls"; echo \$((left - 1)) >"$d/calls"
[ \$left != 1 ] || printf 9 >"\$HOME/.claude/settings.json"
exec "$real" "\$@"
END
                    chmod 755 "$d/fake/{tool}""#
                ))
                .await;
            let step = stand.step(Agent::Claude, Goal::SetUp).await;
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
