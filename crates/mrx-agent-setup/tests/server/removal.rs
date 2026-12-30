//! What goes away with the entries.

use mrx_agent_setup::Goal;
use mrx_agent_setup::write::{HookScript, Written};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const AGENTS: &str = "agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_script_stays_as_long_as_an_agent_needs_it() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        for agent in [Agent::Claude, Agent::Codex] {
            assert_eq!(stand.go(agent, Goal::SetUp).await, Written::Done);
        }
        let look = r#"cd "$HOME"; ls -A; [ ! -e .mremotex ] || ls .mremotex"#;
        assert_eq!(stand.go(Agent::Claude, Goal::Remove).await, Written::Done);
        let one = ".codex\n.local\n.mremotex\nagent-status.sh\nfolders\n";
        assert_eq!(stand.sh(look).await, one, "{shell}");
        assert_eq!(stand.go(Agent::Codex, Goal::Remove).await, Written::Done);
        assert_eq!(stand.sh(look).await, ".local\n", "{shell}");
    }
}

/// The entries are still there, so the script has to be, too.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_script_stays_if_an_entry_does() {
    let stand = Stand::new("dash").await;
    stand.sh(AGENTS).await;
    assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
    let step = stand.step(Agent::Claude, Goal::Remove).await;
    stand.sh(r#"echo >>"$HOME/.claude/settings.json""#).await;
    let written = stand.write(&[step], HookScript::Remove).await;
    assert_eq!(written, [Written::Changed]);
    stand
        .sh(r#"[ -s "$HOME/.mremotex/agent-status.sh" ]"#)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_panes_forget_only_the_removed_agent() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        stand
            .sh(r#"tmux -f /dev/null new-session -d -s x 'sleep 1000'
                tmux split-window -d -t x 'sleep 1000'; tmux split-window -d -t x 'sleep 1000'
                set -- 1:1798300123000000000:claude:done:none:1:2 1:1798300123000000000:codex:done:none:1:2 claude
                for pane in $(tmux list-panes -t x -F '#{pane_id}'); do tmux set-option -p -t $pane @mremotex_status "$1"; shift; done"#)
            .await;
        stand
            .write_all(&[], HookScript::Keep, &[Agent::Claude, Agent::Qwen])
            .await;
        let left = stand
            .sh("tmux list-panes -t x -F '#{@mremotex_status}'")
            .await;
        let expected = "\n1:1798300123000000000:codex:done:none:1:2\nclaude\n";
        assert_eq!(left, expected, "{shell}");
        stand.sh("tmux kill-session -t x").await;
    }
}
