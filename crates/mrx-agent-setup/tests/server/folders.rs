//! OpenCode has a file of its own in folders that may not be there.

use mrx_agent::hook::plugin;
use mrx_agent_setup::edit::Refused;
use mrx_agent_setup::write::Written;
use mrx_agent_setup::{Goal, State};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const AGENT: Agent = Agent::OpenCode;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn only_our_file_and_the_folders_that_we_have_made_go_away() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh("agent opencode 'opencode v2.7.0'").await;
        for (before, meanwhile, left) in [
            (":", ":", "."),
            ("mkdir -p opencode", ":", ".\n./opencode"),
            (
                "mkdir -p opencode/plugins",
                ":",
                ".\n./opencode\n./opencode/plugins",
            ),
            // The person had an empty folder of this name.
            (
                "mkdir -p opencode/plugins/mremotex",
                ":",
                ".\n./opencode\n./opencode/plugins\n./opencode/plugins/mremotex",
            ),
            (
                ":",
                "mkdir opencode/plugins/other",
                ".\n./opencode\n./opencode/plugins\n./opencode/plugins/other",
            ),
            (
                ":",
                "echo x >opencode/plugins/mremotex/notes",
                ".\n./opencode\n./opencode/plugins\n./opencode/plugins/mremotex\n./opencode/plugins/mremotex/notes",
            ),
        ] {
            stand
                .sh(&format!(
                    r#"rm -rf "$HOME/.config" "$HOME/.mremotex"; mkdir "$HOME/.config"; cd "$HOME/.config"; {before}"#
                ))
                .await;
            assert_eq!(
                stand.go(AGENT, Goal::SetUp).await,
                Written::Done,
                "{shell} {before}"
            );
            let file =
                r#"cd "$HOME/.config/opencode/plugins/mremotex"; stat -c %a tui.ts; cat tui.ts"#;
            assert_eq!(stand.sh(file).await, format!("600\n{}", plugin::TEXT));
            stand
                .sh(&format!(r#"cd "$HOME/.config"; {meanwhile}"#))
                .await;
            assert_eq!(stand.go(AGENT, Goal::Remove).await, Written::Done);
            let look = stand.sh(r#"cd "$HOME/.config"; find . | sort"#).await;
            assert_eq!(look.trim_end(), left, "{shell} {before} {meanwhile}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_foreign_file_at_the_place_of_ours_stays() {
    let stand = Stand::new("dash").await;
    stand
        .sh(
            r#"agent opencode 'opencode v2.7.0'; mkdir -p "$HOME/.config/opencode/plugins/mremotex"
            echo 'export default {}' >"$HOME/.config/opencode/plugins/mremotex/tui.ts""#,
        )
        .await;
    for goal in [Goal::SetUp, Goal::Remove] {
        let row = stand.row(AGENT, goal).await;
        assert!(!row.has_step());
        assert!(matches!(row.state, State::Refused(Refused::UnknownShape)));
    }
}

/// The folder of the plugins is a link into the files that the person keeps in git.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_folder_can_be_behind_a_link() {
    let stand = Stand::new("busybox sh").await;
    stand
        .sh(r#"agent opencode 'opencode v2.7.0'; mkdir -p "$HOME/.config/opencode" "$HOME/dotfiles/plugins"
            ln -s ../../dotfiles/plugins "$HOME/.config/opencode/plugins""#)
        .await;
    assert_eq!(stand.go(AGENT, Goal::SetUp).await, Written::Done);
    let look = r#"cd "$HOME"; readlink .config/opencode/plugins; find dotfiles | sort"#;
    assert_eq!(
        stand.sh(look).await,
        "../../dotfiles/plugins\ndotfiles\ndotfiles/plugins\ndotfiles/plugins/mremotex\ndotfiles/plugins/mremotex/tui.ts\n"
    );
    assert_eq!(stand.go(AGENT, Goal::Remove).await, Written::Done);
    let left = "../../dotfiles/plugins\ndotfiles\ndotfiles/plugins\n";
    assert_eq!(stand.sh(look).await, left);
}
