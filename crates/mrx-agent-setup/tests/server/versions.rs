//! How long an agent may take to say its version.

use mrx_core::Agent;

use super::stand::Stand;

/// Antigravity is slow at its first start on a server. It takes six seconds because the others have five.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn only_a_slow_antigravity_is_waited_for() {
    let stand = Stand::new("dash").await;
    stand
        .sh(r#"for name in agy claude; do
              printf '#!/bin/sh\nsleep 6\necho 2.1.358\n' >"$HOME/.local/bin/$name"
              chmod 755 "$HOME/.local/bin/$name"
            done"#)
        .await;
    let found = stand.find().await;
    let versions = found.agents.iter().map(|found| {
        let program = found.program.as_ref().unwrap();
        (found.agent, program.version.is_some())
    });
    let versions: Vec<_> = versions.collect();
    assert_eq!(
        versions,
        [(Agent::Claude, false), (Agent::Antigravity, true)]
    );
}
