//! What goes away with the entries.

use mrx_agent_setup::Goal;
use mrx_agent_setup::find::Place;
use mrx_agent_setup::write::{HookScript, Written, check};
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
        // Nobody can say what is in the file of Codex.
        for (spoil, back) in [
            ("chmod 0", "chmod 600"),
            ("printf x >>", "/usr/bin/truncate -s -1"),
        ] {
            let file = r#""$HOME/.codex/hooks.json""#;
            stand.sh(&format!("{spoil} {file}")).await;
            assert_eq!(stand.go(Agent::Claude, Goal::Remove).await, Written::Done);
            stand
                .sh(r#"[ -e "$HOME/.mremotex/agent-status.sh" ]"#)
                .await;
            stand.sh(&format!("{back} {file}")).await;
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
        }
        // A second folder of Claude has entries, too.
        stand.sh(r#"cp -r "$HOME/.claude" "$HOME/second""#).await;
        let step = [stand.step(Agent::Claude, Goal::Remove).await];
        let typed = [Place::new(Agent::Claude, "~/second").unwrap()];
        let mut found = stand.find_with(&typed).await;
        found.agents.retain(|found| found.agent == Agent::Claude);
        assert_eq!(found.agents.len(), 2, "{shell}");
        let hook = HookScript::of(&found, &step, Goal::Remove);
        assert_eq!(hook, HookScript::Keep, "{shell}");
        assert_eq!(stand.write(&step, hook).await, [Written::Done], "{shell}");
        let [second] = typed;
        let found = stand.find_with(&[second, step[0].place().unwrap()]).await;
        assert_eq!(check(&step, &found)[0].1, Written::Done, "{shell}");
        stand.sh(r#"rm -r "$HOME/second""#).await;
        assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);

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
