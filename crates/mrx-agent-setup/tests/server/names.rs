//! Something of the person stands at a name that the script uses for itself.

use mrx_agent_setup::Goal;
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
    }
}
