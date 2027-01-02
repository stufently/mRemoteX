//! The keys of a person stay in the files where they are.

use mrx_agent_setup::Goal;
use mrx_agent_setup::find;
use mrx_agent_setup::write::{HookScript, Written, script};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand, mark};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn no_program_on_the_server_gets_a_key_as_an_argument() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        // Every tool writes down its arguments and its environment.
        stand
            .sh(r#"agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'
                mkdir "$HOME/.claude" "$HOME/.codex"
                echo '{"env": {"KEY": "hunter2-Щука"}}' >"$HOME/.claude/settings.json"
                echo 'key = "hunter2-Щука"' >"$HOME/.codex/config.toml"
                for tool in $(ls "$d/bb" /usr/bin | sort -u); do
                  case $tool in sh | dash | bash | env | tee | busybox | *:) continue ;; esac
                  real=$(command -v "$tool") || continue
                  printf '#!/bin/sh\n{ echo "$0 $*"; /usr/bin/env; } >>"%s/log"\nexec "%s" "$@"\n' "$d" "$real" >"$d/fake/$tool"
                done
                /bin/chmod 755 "$d/fake/"*"#)
            .await;
        let found = stand.find().await;
        let rows = mrx_agent_setup::rows(&found, Goal::SetUp);
        let claude = rows.into_iter().find(|row| row.agent == Agent::Claude);
        let steps = [claude.unwrap().into_step().unwrap()];
        let written = stand.write(&steps, HookScript::Write).await;
        assert_eq!(written, [Written::Done]);
        let log = stand.sh(r#"/bin/cat "$d/log""#).await;
        // Also what reads the settings.
        for tool in ["cat", "cmp", "cp", "mv", "head", "readlink"] {
            assert!(log.contains(&format!("/fake/{tool} ")), "{shell} {tool}");
        }
        assert!(!log.contains("hunter2"), "{shell}");

        let text = script(&steps, HookScript::Write, &[], &mark());
        for shown in [
            format!("{found:?}"),
            format!("{:?}", mrx_agent_setup::rows(&found, Goal::SetUp)),
            format!("{steps:?}"),
            format!("{text:?}"),
        ] {
            assert!(
                !shown.contains("hunter2") && !shown.contains("/home"),
                "{shown}"
            );
        }
        // The answer has the settings, but nothing of the other file.
        let mark = mark();
        let answer = stand.run(find::script(&[], &mark)).await.stdout;
        assert!(!String::from_utf8_lossy(&answer).contains("key = "));
    }
}
