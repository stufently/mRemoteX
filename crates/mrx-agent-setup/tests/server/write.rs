//! A file is changed as a person has agreed, or it stays.

use mrx_agent::hook::script;
use mrx_agent_setup::edit::Setup;
use mrx_agent_setup::find::{Content, Place, ScriptFound};
use mrx_agent_setup::write::{HookScript, Written, check};
use mrx_agent_setup::{Goal, State};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const AGENTS: &str = r#"agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'
    agent agy 1.6.6; agent qwen 0.35.0; agent opencode 'opencode v2.7.0'"#;
/// No line end at the end, and what a shell or `printf` could change.
const SETTINGS: &str = r#"{"a": "it's %s \\n $(touch pwned) `x` щ",
	"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say \"done\""}]}]}}"#;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn all_agents_are_set_up_and_cleaned_again() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        stand
            .sh(&format!(
                "mkdir -p \"$HOME/.claude\" \"$HOME/.config/opencode/plugins\"\n\
                 printf '\\357\\273\\277' >\"$d/was\"; printf '%s\\r\\n' '{}' >>\"$d/was\"\n\
                 cp \"$d/was\" \"$HOME/.claude/settings.json\"; chmod 640 \"$HOME/.claude/settings.json\"\n\
                 chgrp shared \"$HOME/.claude/settings.json\"",
                SETTINGS.replace('\'', r"'\''")
            ))
            .await;
        let before = stand.sh(r#"cd "$HOME"; find . | sort"#).await;

        let steps: Vec<_> = stand.rows(Goal::SetUp).await;
        let steps: Vec<_> = steps
            .into_iter()
            .filter_map(|row| row.into_step())
            .collect();
        assert_eq!(steps.len(), 5);
        let written = stand.write(&steps, HookScript::Write).await;
        assert_eq!(written, [Written::Done; 5], "{shell}");
        let found = stand.find().await;
        assert_eq!(found.script, ScriptFound::Current);
        assert!(
            check(&steps, &found)
                .iter()
                .all(|(_, written)| *written == Written::Done)
        );
        for row in stand.rows(Goal::SetUp).await {
            assert!(!row.has_step());
            assert!(matches!(
                row.state,
                State::Known {
                    setup: Setup::SetUp,
                    ..
                }
            ));
        }
        let rights = r#"cd "$HOME"; stat -c '%a %U %G' .claude/settings.json .claude/settings.json.mremotex-*
            stat -c %a .codex/hooks.json .codex .mremotex .mremotex/agent-status.sh
            cmp "$d/was" .claude/settings.json.mremotex-*; ls -A .mremotex; find . -name '*new'"#;
        assert_eq!(
            stand.sh(rights).await,
            "640 mrx shared\n640 mrx shared\n600\n700\n700\n700\nagent-status.sh\nfolders\n"
        );
        let text = stand.sh(r#"cat "$HOME/.mremotex/agent-status.sh""#).await;
        assert_eq!(text, script::TEXT);

        let found = stand.find().await;
        let steps = mrx_agent_setup::rows(&found, Goal::Remove);
        let steps: Vec<_> = steps
            .into_iter()
            .filter_map(|row| row.into_step())
            .collect();
        assert_eq!(steps.len(), 5);
        let hook = HookScript::of(&found, &steps, Goal::Remove);
        assert_eq!(hook, HookScript::Remove);
        assert_eq!(
            stand.write(&steps, hook).await,
            [Written::Done; 5],
            "{shell}"
        );
        assert!(
            check(&steps, &stand.find().await)
                .iter()
                .all(|(_, written)| *written == Written::Done)
        );
        let after = r#"cd "$HOME"; cmp "$d/was" .claude/settings.json; rm .claude/settings.json.mremotex-*
            find . | sort; [ ! -e pwned ]; [ ! -e /home/mrx/pwned ]"#;
        assert_eq!(stand.sh(after).await, before, "{shell}");
    }
}

/// The largest file, with every byte in its place.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_large_file_gets_through_every_shell() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand
            .sh(r#"agent claude '2.1.358 (Claude Code)'; mkdir "$HOME/.claude"
                { printf '{"a": "'; yes "it's щ" | tr -d '\n' | head -c 999999 | iconv -c -f UTF-8 -t UTF-8 || :; printf '"}'; } >"$d/was"
                cp "$d/was" "$HOME/.claude/settings.json"
                for x in 1 2 3 4; do mkdir "$HOME/$x"; cp "$d/was" "$HOME/$x/settings.json"; done"#)
            .await;
        // All of them together would be more than the answer can have.
        let typed = ["~/1", "~/2", "~/3", "~/4"];
        let typed = typed.map(|folder| Place::new(Agent::Claude, folder).unwrap());
        let found = stand.find_with(&typed).await;
        let texts = found.agents.iter();
        let texts = texts.filter(|found| matches!(found.file.content, Content::Text(_)));
        assert_eq!((found.agents.len(), texts.count()), (5, 4), "{shell}");
        assert_eq!(
            stand.go(Agent::Claude, Goal::SetUp).await,
            Written::Done,
            "{shell}"
        );
        assert_eq!(
            stand.go(Agent::Claude, Goal::Remove).await,
            Written::Done,
            "{shell}"
        );
        stand
            .sh(r#"cmp "$d/was" "$HOME/.claude/settings.json""#)
            .await;
    }
}

/// One step that fails does not stop the others, and without the script there are no entries.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_foreign_script_stays_and_nothing_else_is_written() {
    let stand = Stand::new("dash").await;
    stand.sh(AGENTS).await;
    let steps = [
        stand.step(Agent::Codex, Goal::SetUp).await,
        stand.step(Agent::Claude, Goal::SetUp).await,
    ];
    stand
        .sh(
            r#"mkdir "$HOME/.mremotex" "$HOME/.codex"; echo mine >"$HOME/.mremotex/agent-status.sh"
            echo x >"$HOME/.codex/hooks.json""#,
        )
        .await;
    let written = stand.write(&steps, HookScript::Write).await;
    assert_eq!(written[1], Written::Failed);
    assert_ne!(written[0], Written::Done);
    stand.write(&[], HookScript::Remove).await;
    let look = r#"cat "$HOME/.mremotex/agent-status.sh"; ls -A "$HOME""#;
    assert_eq!(stand.sh(look).await, "mine\n.codex\n.local\n.mremotex\n");
    assert_eq!(stand.find().await.script, ScriptFound::Foreign);

    stand.sh(r#"rm "$HOME/.mremotex/agent-status.sh""#).await;
    let written = stand.write(&steps, HookScript::Write).await;
    assert_eq!(written, [Written::Changed, Written::Done]);
    let found = stand.find().await;
    let checked = check(&steps, &found)
        .into_iter()
        .map(|(_, written)| written);
    assert_eq!(
        checked.collect::<Vec<_>>(),
        [Written::Changed, Written::Done]
    );
    let claude = found
        .agents
        .iter()
        .find(|found| found.agent == Agent::Claude);
    assert!(matches!(claude.unwrap().file.content, Content::Text(_)));
}

/// A server with one place for a channel: each script has to be over before the next one.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn one_channel_is_enough() {
    let stand = Stand::on("dash", 2226, "mrx").await;
    stand.sh(AGENTS).await;
    assert_eq!(stand.go(Agent::Qwen, Goal::SetUp).await, Written::Done);
    assert_eq!(stand.go(Agent::Qwen, Goal::Remove).await, Written::Done);
}
