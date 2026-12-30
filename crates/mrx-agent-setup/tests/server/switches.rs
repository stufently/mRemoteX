//! What else turns our hooks off on a server.

use mrx_agent_setup::Goal;
use mrx_agent_setup::edit::Warning;
use mrx_core::Agent;

use super::stand::Stand;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_switches_of_codex_are_told_without_its_settings() {
    let agent = Agent::Codex;
    let stand = Stand::new("busybox sh").await;
    stand
        .sh(r#"agent codex 'codex-cli 0.180.0'; mkdir "$HOME/.codex""#)
        .await;
    let (off, two) = (Warning::HooksOff, Warning::TwoPlaces);
    for (config, warnings) in [
        ("[features]\nhooks = false # x", vec![off]),
        ("features.hooks = false", vec![off]),
        ("features = { a = 1, hooks = false }", vec![off]),
        ("[features]\nhooks = true\n[other]\nhooks = false", vec![]),
        (
            "[[hooks.Stop]]\n[[hooks.Stop.hooks]]\ncommand = \"x\"",
            vec![two],
        ),
        // Only what a person has allowed.
        (
            "[hooks.state.\"/x:stop:0:0\"]\ntrusted_hash = \"x\"",
            vec![],
        ),
        ("key = \"hunter2\"", vec![]),
    ] {
        stand
            .sh(&format!(
                "cat >\"$HOME/.codex/config.toml\" <<'END'\n{config}\nEND"
            ))
            .await;
        let row = stand.row(agent, Goal::SetUp).await;
        assert_eq!(row.warnings, warnings, "{config}");
    }
}
