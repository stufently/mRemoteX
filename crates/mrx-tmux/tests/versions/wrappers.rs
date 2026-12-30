//! Agents that a script has started and waits for. tmux sees only the script.

use mrx_agent::{Source, Status};
use mrx_core::Agent;

use super::agents::{AGENT, ASKS};
use super::stand::{SERVERS, Stand, mark};

/// Every program says when it runs. `claude` and `node` are shells with these names.
const PROGRAMS: &str = r#"mkdir ~/t/scripts; mkfifo ~/t/never
cat >~/t/wrap <<'END'
#!/bin/bash
"$@" <&0 &
wait
echo >>~/t/ready
read -r line </dev/tty
END
cat >~/t/waits <<'END'
#!/bin/bash
echo >>~/t/ready
read -r line
END
cat >~/t/own-group <<'END'
#!/bin/bash
set -m
~/t/claude -c 'echo >>~/t/ready; read -r line <~/t/never; :' &
read -r line
END
chmod +x ~/t/wrap ~/t/waits ~/t/own-group
for name in qwen qwen-server server.js scripts/codex; do cp ~/t/waits ~/t/$name; done
for name in claude node opencode opencode2 opencode.exe; do cp /bin/bash ~/t/$name; done"#;

impl Stand {
    /// Waits until so many programs have said that they run.
    async fn ready(&self, count: usize) {
        self.sh(&format!(
            "i=0; until [ \"$(cat ~/t/ready 2>/dev/null | wc -l)\" -ge {count} ]\n\
             do i=$((i+1)); [ $i -lt 400 ]; sleep 0.05; done"
        ))
        .await;
    }

    async fn window(&self, command: &str) {
        let command = format!("tmux new-window -d -t '$0:' \"exec {command}\"");
        self.sh(&command).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn an_agent_is_found_behind_the_script_that_waits_for_it() {
    let claude = Some(Agent::Claude);
    let programs = [
        ("~/t/wrap ~/t/claude ~/t/waits", claude),
        ("~/t/wrap ~/t/wrap ~/t/wrap ~/t/claude ~/t/waits", claude),
        ("~/t/wrap ~/t/node ~/t/qwen", Some(Agent::Qwen)),
        ("~/t/wrap ~/t/node ~/t/qwen claude", Some(Agent::Qwen)),
        ("~/t/wrap ~/t/opencode ~/t/waits", Some(Agent::OpenCode)),
        ("~/t/wrap ~/t/opencode2 ~/t/waits", Some(Agent::OpenCode)),
        // Its server.
        ("~/t/wrap ~/t/opencode.exe ~/t/waits", None),
        // Too deep, only a word of a prompt, a script with the name, and another group.
        (
            "~/t/wrap ~/t/wrap ~/t/wrap ~/t/wrap ~/t/claude ~/t/waits",
            None,
        ),
        ("~/t/wrap ~/t/node ~/t/server.js ~/t/claude", None),
        // There is also a file with the shorter name.
        ("~/t/wrap ~/t/node ~/t/qwen-server", None),
        ("~/t/wrap ~/t/scripts/codex", None),
        ("~/t/own-group", None),
    ];
    for server in &SERVERS {
        let version = server.version;
        let stand = Stand::new(server).await;
        stand.sh(PROGRAMS).await;
        // In a shell with job control.
        stand.created("x", "~/t/claude ~/t/waits").await;
        for (program, _) in programs {
            stand.window(program).await;
        }
        stand.ready(programs.len() + 1).await;
        for shell in ["dash", "busybox sh", "bash --posix"] {
            let found = stand.poll_by(shell, mark()).await;
            let panes = &found.sessions[0].panes;
            assert_eq!(panes[0].agent, claude, "{version:?} {shell}");
            for (pane, (program, agent)) in panes[1..].iter().zip(programs) {
                assert_eq!(pane.agent, agent, "{version:?} {shell}: {program}");
            }
        }

        // Ctrl+Z, and the end of an agent whose script goes on.
        stand
            .sh("tmux send-keys -t %0 C-z\n\
                 pid=$(tmux display-message -p -t %1 '#{pane_pid}')\n\
                 kill -KILL $(cat /proc/$pid/task/$pid/children)")
            .await;
        stand.ready(programs.len() + 2).await;
        let session = stand.when(|panes| panes[0].agent.is_none()).await;
        assert_eq!(session.panes[1].agent, None, "{version:?}");
        assert_eq!(session.panes[2].agent, claude, "{version:?}");
        stand.stop_tmux().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_report_counts_also_behind_a_script() {
    for server in &SERVERS {
        let version = server.version;
        let stand = Stand::new(server).await;
        stand.sh(PROGRAMS).await;
        stand.sh(AGENT).await;
        stand
            .sh(r"cat >~/t/says <<'END'
printf '\033]7501;state=done:app=claude-code\033\\'
. ~/t/waits
END")
            .await;
        stand.created("x", "").await;
        stand.window("~/t/wrap ~/t/agent 0").await;
        stand.window("~/t/wrap ~/t/claude ~/t/says").await;
        stand.ready(1).await;
        // tmux may still have to read what the program says.
        let has_state = version.minor >= 9;
        let session = stand
            .when(|panes| panes[1].raw.is_some() && panes[2].raw.is_some() == has_state)
            .await;
        let seen = |number: usize| {
            let pane = &session.panes[number];
            let raw = pane.raw.as_ref();
            (pane.agent, raw.map(|raw| (raw.source, raw.status)))
        };
        let claude = Some(Agent::Claude);
        assert_eq!(seen(1), (claude, Some((Source::Hook, ASKS))), "{version:?}");
        let told = has_state.then_some((Source::Tmux, Status::Done));
        assert_eq!(seen(2), (claude, told), "{version:?}");

        stand
            .sh("for pane in 1 2; do\n\
                 pid=$(tmux display-message -p -t %$pane '#{pane_pid}')\n\
                 kill -KILL $(cat /proc/$pid/task/$pid/children); done")
            .await;
        stand.ready(3).await;
        for pane in &stand.poll().await.sessions[0].panes {
            assert_eq!((pane.agent, &pane.raw), (None, &None), "{version:?}");
        }
        stand.stop_tmux().await;
    }
}
