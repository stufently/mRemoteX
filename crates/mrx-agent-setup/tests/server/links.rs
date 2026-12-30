//! Links in the folders of an agent.

use mrx_agent_setup::edit::{Refused, Setup};
use mrx_agent_setup::find::ScriptFound;
use mrx_agent_setup::write::{HookScript, Written};
use mrx_agent_setup::{Goal, State};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const CLAUDE: &str = r#"agent claude '2.1.358 (Claude Code)'
    mkdir -p "$HOME/.claude" "$HOME/dotfiles/claude""#;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_file_behind_a_link_is_changed_and_the_link_stays() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(CLAUDE).await;
        for (links, target) in [
            ("ln -s ../dotfiles/claude/s.json settings.json", "link"),
            (
                r#"ln -s "$HOME/.claude/second" settings.json; ln -s ../dotfiles/claude/s.json second"#,
                "link",
            ),
            (
                r#"cd ..; rmdir .claude; ln -s dotfiles/claude .claude; mv dotfiles/claude/s.json dotfiles/claude/settings.json"#,
                "folder",
            ),
        ] {
            stand
                .sh(&format!(
                    r#"rm -rf "$HOME/.claude" "$HOME/dotfiles"; mkdir -p "$HOME/.claude" "$HOME/dotfiles/claude"
                    printf '{{"a": 1}}' >"$HOME/dotfiles/claude/s.json"; cd "$HOME/.claude"; {links}"#
                ))
                .await;
            let look =
                r#"cd "$HOME"; find . -type l | sort | while read -r x; do readlink "$x"; done"#;
            let before = stand.sh(look).await;
            assert_eq!(
                stand.go(Agent::Claude, Goal::SetUp).await,
                Written::Done,
                "{shell} {links}"
            );
            assert_eq!(stand.sh(look).await, before);
            // The copy is next to the real file.
            let files =
                r#"cd "$HOME/dotfiles/claude"; ls | wc -l; cat s*.json | grep -c agent-status.sh"#;
            assert_eq!(stand.sh(files).await, "2\n11\n", "{target}");
            assert_eq!(stand.go(Agent::Claude, Goal::Remove).await, Written::Done);
            assert_eq!(stand.sh(look).await, before);
            assert_eq!(
                stand.sh(r#"cat "$HOME"/dotfiles/claude/s*.json"#).await,
                r#"{"a": 1}"#
            );
        }
    }
}

/// The person has made a link of the file that was new with our entries.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn no_link_loses_its_file() {
    let stand = Stand::new("dash").await;
    stand.sh(CLAUDE).await;
    assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
    stand
        .sh(r#"mv "$HOME/.claude/settings.json" "$HOME/dotfiles/s.json"; ln -s ../dotfiles/s.json "$HOME/.claude/settings.json""#)
        .await;
    assert_eq!(stand.go(Agent::Claude, Goal::Remove).await, Written::Done);
    assert_eq!(
        stand.sh(r#"cat "$HOME/.claude/settings.json""#).await,
        "{}\n"
    );

    // The file of OpenCode cannot be an empty one.
    stand.sh("agent opencode 'opencode v2.7.0'").await;
    assert_eq!(stand.go(Agent::OpenCode, Goal::SetUp).await, Written::Done);
    stand
        .sh(r#"cd "$HOME/.config/opencode/plugins/mremotex"; mv tui.ts "$HOME/dotfiles/"; ln -s "$HOME/dotfiles/tui.ts" tui.ts"#)
        .await;
    let row = stand.row(Agent::OpenCode, Goal::Remove).await;
    assert!(!row.has_step());
    assert!(matches!(row.state, State::Refused(Refused::NotPlain)));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_file_that_cannot_be_replaced_as_it_is_stays() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(CLAUDE).await;
        for (make, refused) in [
            ("ln -s ../dotfiles/none settings.json", Refused::BrokenLink),
            ("ln -s settings.json settings.json", Refused::BrokenLink),
            (
                r#"rmdir "$HOME/.claude"; ln -s nowhere "$HOME/.claude""#,
                Refused::BrokenLink,
            ),
            ("mkdir settings.json", Refused::NotPlain),
            ("mkfifo settings.json", Refused::NotPlain),
            (
                "echo '{}' >settings.json; ln settings.json second",
                Refused::NotPlain,
            ),
            (
                "echo '{}' >settings.json; chmod 0 settings.json",
                Refused::NotPlain,
            ),
            (
                "echo '{}' >settings.json; chmod 400 settings.json",
                Refused::NotPlain,
            ),
            ("echo '{}' >settings.json; chmod 500 .", Refused::NotPlain),
            // Of another user, in a folder of this one.
            (
                "ln -s /home/mrx/of-root/settings.json settings.json",
                Refused::NotPlain,
            ),
            (
                "head -c 1048577 /dev/zero >settings.json",
                Refused::TooLarge,
            ),
        ] {
            stand
                .sh(&format!(
                    r#"[ ! -d "$HOME/.claude" ] || chmod 700 "$HOME/.claude"; rm -rf "$HOME/.claude"
                    mkdir "$HOME/.claude"; cd "$HOME/.claude"; {make}"#
                ))
                .await;
            let row = stand.row(Agent::Claude, Goal::SetUp).await;
            assert!(!row.has_step());
            match row.state {
                State::Refused(state) => assert_eq!(state, refused, "{shell} {make}"),
                other => panic!("{shell} {make}: {other:?}"),
            }
        }
        // Our own folder leads to another one.
        stand
            .sh(r#"chmod -R u+rwx "$HOME/.claude"; rm -rf "$HOME/.claude"
                mkdir "$HOME/other"; ln -s other "$HOME/.mremotex""#)
            .await;
        assert_eq!(stand.find().await.script, ScriptFound::Foreign, "{shell}");
        stand.write(&[], HookScript::Write).await;
        assert_eq!(stand.sh(r#"ls -A "$HOME/other""#).await, "", "{shell}");
    }
}

/// Two folders of one agent, where the second one is made of links into the first.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_file_of_two_folders_is_changed_once() {
    for shell in SHELLS {
        let stand = Stand::of(shell, "mrx-tcsh").await;
        stand
            .sh(r#"agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'
                cd "$HOME"; mkdir -p .claude .claude-2 .codex .codex-2 dotfiles .codex/prompts
                printf '{"a": 1}' >.claude/settings.json; ln -s ../.claude/settings.json .claude-2/
                echo 'model = "x"' >dotfiles/config.toml; ln -s ../dotfiles/config.toml .codex/config.toml
                ln -s "$HOME/.codex/config.toml" .codex-2/config.toml; ln -s ../.codex/prompts .codex-2/prompts
                echo '{}' >.codex/auth.json; echo '{}' >.codex-2/auth.json
                cp /bin/bash "$d/claude"; cp /bin/bash "$d/codex"; wait='while :; do sleep 0.5; done'
                CLAUDE_CONFIG_DIR="$HOME/.claude-2" "$d/claude" -c "$wait" >/dev/null 2>&1 & echo $! >"$d/pids"
                CODEX_HOME="$HOME/.codex-2" "$d/codex" -c "$wait" >/dev/null 2>&1 & echo $! >>"$d/pids"
                sleep 0.3"#)
            .await;
        let home = stand.home();
        let rows = stand.rows(Goal::SetUp).await;
        assert_eq!(rows.len(), 3, "{shell} {rows:?}");
        let mut steps = Vec::new();
        for row in rows {
            let is_second = row.folders == [format!("{home}/.codex-2")];
            match &row.state {
                State::Shared(other) => {
                    assert!(is_second && !row.has_step());
                    assert_eq!(*other, format!("{home}/.codex"));
                }
                State::Known { setup, .. } => {
                    assert_eq!(*setup, Setup::NotSetUp);
                    let folders = if row.agent == Agent::Claude { 2 } else { 1 };
                    assert_eq!((row.folders.len(), is_second), (folders, false));
                }
                other => panic!("{other:?}"),
            }
            steps.extend(row.into_step());
        }
        let written = stand.write(&steps, HookScript::Write).await;
        assert_eq!(written, [Written::Done; 2]);
        let look = r#"cd "$HOME"; ls -A .codex-2; readlink .claude-2/settings.json; ls -A .claude-2
            grep -c agent-status.sh .claude/settings.json; ls .claude | wc -l; ls .codex"#;
        assert_eq!(
            stand.sh(look).await,
            "auth.json\nconfig.toml\nprompts\n../.claude/settings.json\nsettings.json\n11\n2\n\
             auth.json\nconfig.toml\nhooks.json\nprompts\n"
        );
        // The first folder has the file now, and the second one still has no link to it.
        let rows = stand.rows(Goal::SetUp).await;
        assert!(rows.iter().any(|row| matches!(row.state, State::Shared(_))));
        assert!(rows.iter().all(|row| !row.has_step()));
        stand.sh(r#"kill $(cat "$d/pids")"#).await;
    }
}
