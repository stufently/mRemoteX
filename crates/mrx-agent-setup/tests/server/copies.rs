//! What stays next to a file that changes or goes away.

use mrx_agent_setup::Goal;
use mrx_agent_setup::write::Written;
use mrx_core::Agent;

use super::removal::AGENTS;
use super::stand::{SHELLS, Stand};

/// Only a file that this program has written to the last byte goes without a copy.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn what_a_person_has_written_is_never_lost() {
    let claude = (Agent::Claude, ".claude/settings.json");
    let codex = (Agent::Codex, ".codex/hooks.json");
    let open_code = (Agent::OpenCode, ".config/opencode/plugins/mremotex/tui.ts");
    let note = r#"sed -i 's/"type"/"note": "mine", "type"/'"#;
    let rows = [
        (claude, None),
        (codex, None),
        (open_code, None),
        // In our own entry, so nothing else is in the file.
        (claude, Some(note)),
        (codex, Some(note)),
        (open_code, Some("sed -i '$a // mine'")),
    ];
    for shell in SHELLS {
        for ((agent, file), edit) in rows {
            let case = format!("{shell} {agent:?} {edit:?}");
            let stand = Stand::new(shell).await;
            stand.sh(AGENTS).await;
            stand.sh("agent opencode 'opencode v2.7.0'").await;
            assert_eq!(stand.go(agent, Goal::SetUp).await, Written::Done, "{case}");
            if let Some(edit) = edit {
                stand.sh(&format!("cd \"$HOME\"; {edit} {file}")).await;
            }
            stand.sh(&format!("cp \"$HOME/{file}\" \"$d/was\"")).await;
            let (step, hook) = stand.plan(agent, Goal::Remove).await;
            assert!(step.is_deletion(), "{case}");
            assert_eq!(step.keeps_copy(), edit.is_some(), "{case}");
            assert_eq!(stand.write(&[step], hook).await, [Written::Done], "{case}");
            let folder = file.rsplit_once('/').unwrap().0;
            let look = format!(
                r#"cd "$HOME"; [ ! -e {file} ] || echo the file; [ ! -e {folder} ] || echo its folder
                for copy in {file}.mremotex-*; do
                  if [ -e "$copy" ]; then cmp "$copy" "$d/was"; echo a copy; fi
                done"#
            );
            let expected = match edit {
                Some(_) => "its folder\na copy\n",
                None => "",
            };
            assert_eq!(stand.sh(&look).await, expected, "{case}");
        }
    }
}

/// The same for our script, also when a new version takes its place.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_changed_script_leaves_a_copy() {
    let rows = [
        ("", Goal::Remove, ""),
        ("$a # mine", Goal::Remove, "a copy\n"),
        (
            "1s/revision [0-9]*/revision 0/",
            Goal::SetUp,
            "a copy\nthe script\n",
        ),
    ];
    for shell in SHELLS {
        for (edit, goal, expected) in rows {
            let stand = Stand::new(shell).await;
            stand.sh(AGENTS).await;
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
            let spoil = format!(
                r#"cd "$HOME/.mremotex"; sed -i '{edit}' agent-status.sh; cp agent-status.sh "$d/was""#
            );
            stand.sh(&spoil).await;
            let agent = match goal {
                Goal::SetUp => Agent::Codex,
                Goal::Remove => Agent::Claude,
            };
            assert_eq!(stand.go(agent, goal).await, Written::Done, "{shell} {edit}");
            let look = r#"cd "$HOME"
                for copy in .mremotex/agent-status.sh.mremotex-*; do
                  if [ -e "$copy" ]; then cmp "$copy" "$d/was"; echo a copy; fi
                done
                [ ! -e .mremotex/agent-status.sh ] || echo the script"#;
            assert_eq!(stand.sh(look).await, expected, "{shell} {edit}");
        }
    }
}
