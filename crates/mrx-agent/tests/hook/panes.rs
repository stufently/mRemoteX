//! Only the pane of the agent gets a status.

use mrx_core::Agent;

use super::process::written;
use super::stand::{SERVERS, SHELLS, Stand, program};

/// All windows of Codex can have one process in the background that runs the hooks of all of them,
/// with the pane of the first one in its environment.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn no_status_gets_into_a_foreign_pane() {
    for host in SERVERS {
        let stand = Stand::new(host).await;
        let options = "list-panes -a -F '#{pane_id}#{@mremotex_status}'";
        let before = stand.tmux(options).await;
        for shell in SHELLS {
            for agent in [Agent::Claude, Agent::Codex] {
                let (name, hook) = (program(agent), stand.hook(shell, agent, "prompt"));
                // The process in the background has no terminal, but the first window as a parent.
                let program = stand.run(agent);
                let shared = format!(
                    "setsid {} &\n\
                     until [ -s $d/shared.up ]; do sleep 0.05; done",
                    program.replace(&format!("serve {name}"), "serve shared")
                );
                stand.job(name, &format!("{shared} >/dev/null 2>&1")).await;
                // It does not even ask tmux: no terminal is the number 0, and that can be a pane.
                stand
                    .sh("printf '#!/bin/sh\n: >%s/asked\nexec %s \"$@\"\n' $d $(command -v tmux) >$d/fake/tmux\n\
                         chmod +x $d/fake/tmux")
                    .await;
                assert_eq!(
                    written(&stand, "shared", &hook).await,
                    "",
                    "{host} {shell} {agent:?}"
                );
                let asked = stand.sh("rm $d/fake/tmux; ls $d").await;
                assert!(!asked.contains("asked"), "{host} {shell} {agent:?}");
                stand
                    .sh("read -r _ pid _ <$d/shared.up; kill $pid; rm -f $d/shared.*")
                    .await;
                // Another pane, one that does not exist and what is no pane at all.
                let panes =
                    "%0 %99 %% % 0 '' '%0;kill-pane' '%0 ' '%0;' '#{pane_id}' '=x:' '%0#(id)'";
                let job = format!(
                    "for pane in {panes}; do echo '{{}}' | TMUX_PANE=$pane {hook}; echo $?; done\n\
                     echo '{{}}' | TMUX= {hook}; echo $?\n\
                     (unset TMUX TMUX_PANE; echo '{{}}' | {hook}; echo $?)"
                );
                let said = stand.job(name, &job).await;
                assert_eq!(said, "0\n".repeat(14), "{host} {shell} {agent:?}");
            }
        }
        assert_eq!(stand.tmux(options).await, before, "{host}");
        stand.stop().await;
    }
}

/// The number of a terminal is in two parts as soon as it is over 255.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_server_can_have_many_terminals() {
    let stand = Stand::empty("tmux-3-8").await;
    stand
        .sh(&format!(
            "for i in $(seq 260); do echo \"new-window -d -t x: 'exec sleep 1000'\"; done >$d/many\n\
             tmux -L {} source-file $d/many",
            stand.name
        ))
        .await;
    let [pane, ..] = stand.open("claude", &stand.run(Agent::Claude)).await;
    let terminal = stand
        .tmux(&format!("display-message -p -t {pane} '#{{pane_tty}}'"))
        .await;
    let number: u32 = terminal
        .trim()
        .trim_start_matches("/dev/pts/")
        .parse()
        .unwrap();
    assert!(number > 255, "{number}");
    for shell in SHELLS {
        let option = written(&stand, "claude", &stand.hook(shell, Agent::Claude, "asks")).await;
        assert!(option.contains(":blocked:permission:"), "{shell}: {option}");
    }
    stand.stop().await;
}
