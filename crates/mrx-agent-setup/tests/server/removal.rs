//! What goes away with the entries.

use mrx_agent_setup::find::Place;
use mrx_agent_setup::write::{HookScript, Written, check};
use mrx_agent_setup::{Goal, Row, rows};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const AGENTS: &str = "agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'";
const PANES: &str = r#"tmux -f /dev/null new-session -d -s x -x 200 -y 100 'sleep 1000'
for _ in 2 3 4 5; do tmux split-window -d -t x 'sleep 1000'; tmux select-layout -t x tiled; done
set -- 1:1:claude:done:none:1:2 1:1:codex:done:none:1:2 1:1:qwen:done:none:1:2 1:1:opencode:done:none:1:2 claude
for pane in $(tmux list-panes -t x -F '#{pane_id}'); do tmux set-option -p -t $pane @mremotex_status "$1"; shift; done"#;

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
            let step = stand.step(agent, Goal::Remove).await;
            assert!(step.is_deletion(), "{case}");
            assert_eq!(step.keeps_copy(), edit.is_some(), "{case}");
            assert_eq!(stand.go(agent, Goal::Remove).await, Written::Done, "{case}");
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

/// The hooks of an agent that could not be removed go on, so its panes keep their state. Claude has
/// two folders, and only the first one cannot go. Qwen has nothing that has to go.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_panes_forget_only_the_removed_agents() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        stand.sh(r#"mkdir "$HOME/.claude" "$HOME/second""#).await;
        let steps = async |goal| {
            let typed =
                ["~/.claude", "~/second"].map(|folder| Place::new(Agent::Claude, folder).unwrap());
            let mut found = stand.try_find(&typed).await.unwrap();
            let home = stand.home();
            found.agents.retain(|agent| agent.folder.starts_with(&home));
            let mut steps: Vec<_> = rows(&found, goal)
                .into_iter()
                .filter_map(Row::into_step)
                .collect();
            steps.sort_by_key(|step| step.agent);
            steps
        };
        let set_up = steps(Goal::SetUp).await;
        let agents: Vec<_> = set_up.iter().map(|step| step.agent).collect();
        assert_eq!(agents, [Agent::Claude, Agent::Claude, Agent::Codex]);
        let written = stand.write(&set_up, HookScript::Write).await;
        assert_eq!(written, [Written::Done; 3], "{shell}");
        stand.sh(PANES).await;
        let remove = steps(Goal::Remove).await;
        stand.sh(r#"echo >>"$HOME/.claude/settings.json""#).await;
        let forget = [Agent::Claude, Agent::Codex, Agent::Qwen];
        let written = stand.write_all(&remove, HookScript::Remove, &forget).await;
        let left = stand
            .sh("tmux list-panes -t x -F '#{@mremotex_status}'")
            .await;
        stand.sh("tmux kill-session -t x").await;
        let one_stays = [Written::Changed, Written::Done, Written::Done];
        assert_eq!(written, one_stays, "{shell}");
        let expected = "1:1:claude:done:none:1:2\n\n\n1:1:opencode:done:none:1:2\nclaude\n";
        assert_eq!(left, expected, "{shell}");
    }
}
