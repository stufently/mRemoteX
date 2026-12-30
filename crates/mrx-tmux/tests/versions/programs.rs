//! Agents that no hook has reported, with programs that only have their names.

use std::time::Instant;

use mrx_agent::{Raw, Source};
use mrx_core::Agent;

use super::agents::{ASKS, WAIT};
use super::common::PATIENCE;
use super::stand::{SERVERS, Stand, mark};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn qwen_is_what_node_runs() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        stand
            .sh(
                "mkdir ~/t/qwen-x; for name in qwen server.js qwen-x/index.js\n\
                 do echo 'read -r line' >~/t/$name; done",
            )
            .await;
        // In a shell, so that the program is not the process of the pane.
        stand.created("x", "(exec -a node bash ~/t/qwen)").await;
        for program in ["server.js", "server.js ~/t/qwen", "qwen-x/index.js"] {
            stand
                .sh(&format!(
                    "tmux new-window -d -t '$0:' 'exec bash -c \"exec -a node bash ~/t/{program}\"'"
                ))
                .await;
        }
        let nodes = "tmux list-panes -s -t '$0' -F '#{pane_current_command}'";
        let start = Instant::now();
        while stand.sh(nodes).await != "node\n".repeat(4) {
            assert!(start.elapsed() < PATIENCE, "{:?}", server.version);
        }
        for shell in ["dash", "busybox sh", "bash --posix"] {
            let found = stand.poll_by(shell, mark()).await;
            let panes = found.sessions[0].panes.iter();
            let agents: Vec<_> = panes.map(|pane| pane.agent).collect();
            let expected = [Some(Agent::Qwen), None, None, None];
            assert_eq!(agents, expected, "{:?} {shell}", server.version);
        }
        stand.stop_tmux().await;
    }
}

/// Before 3.9 tmux drops what a program says about itself.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn tmux_3_9_reads_the_reports_itself() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        // "approve"
        let says = r"printf '\033]7501;state=blocked:kind=permission:app=claude-code:msg=YXBwcm92ZQ==\033\\'";
        stand
            .created("x", &format!("{says}; exec -a claude bash {WAIT}"))
            .await;
        // This one has ended, and nobody has told tmux.
        let ended = format!("cat >~/t/ended <<'END'\n{says}\nexec bash --norc\nEND");
        stand.sh(&ended).await;
        stand
            .sh("tmux new-window -d -t '$0:' 'exec bash ~/t/ended'")
            .await;
        let has_state = server.version.minor >= 9;
        let states = "tmux list-panes -s -t '$0' -F '#{pane_program_state}'";
        let start = Instant::now();
        while has_state && stand.sh(states).await != "blocked\nblocked\n" {
            assert!(start.elapsed() < PATIENCE);
        }
        let session = stand
            .when(|panes| panes[0].agent == Some(Agent::Claude))
            .await;
        let raw = Raw {
            source: Source::Tmux,
            status: ASKS,
            maybe: false,
            stamp: None,
            message: Some("approve".to_owned()),
        };
        let expected = has_state.then_some(raw);
        assert_eq!(session.panes[0].raw, expected, "{:?}", server.version);
        let ended = &session.panes[1];
        assert_eq!((ended.agent, ended.raw.as_ref()), (None, None));
        stand.stop_tmux().await;
    }
}
