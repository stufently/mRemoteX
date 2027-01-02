//! Which agents and which folders are found.

use mrx_agent::hook::events::Version;
use mrx_agent_setup::edit::{Refused, Setup};
use mrx_agent_setup::find::{Place, ScriptFound, SetupProblem};
use mrx_agent_setup::{Goal, State};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn every_agent_is_found_with_its_version_and_its_folder() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        assert!(stand.find().await.agents.is_empty());
        stand
            .sh(
                r#"agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'
                agent agy 1.6.6; agent qwen 0.35.0; agent opencode2 'opencode v2.7.0'"#,
            )
            .await;
        let found = stand.find().await;
        assert_eq!(found.script, ScriptFound::Missing);
        let home = stand.home();
        let expected = [
            (Agent::Claude, (2, 1, 358), ".claude", "settings.json"),
            (Agent::Codex, (0, 180, 0), ".codex", "hooks.json"),
            (
                Agent::Antigravity,
                (1, 6, 6),
                ".gemini/config",
                "hooks.json",
            ),
            (Agent::Qwen, (0, 35, 0), ".qwen", "settings.json"),
            (
                Agent::OpenCode,
                (2, 7, 0),
                ".config/opencode",
                "plugins/mremotex/tui.ts",
            ),
        ];
        assert_eq!(found.agents.len(), expected.len());
        for (found, (agent, (major, minor, patch), folder, file)) in
            found.agents.iter().zip(expected)
        {
            let program = found.program.as_ref().unwrap();
            assert!(program.path.starts_with(&home));
            let version = Version {
                major,
                minor,
                patch,
            };
            assert_eq!(
                (found.agent, program.version.unwrap().version),
                (agent, version)
            );
            assert_eq!(found.folder, format!("{home}/{folder}"));
            assert_eq!(found.file.path, format!("{home}/{folder}/{file}"));
            assert_eq!(found.file.real, found.file.path);
        }
        // Nothing has come into the home by the search.
        assert_eq!(stand.sh(r#"cd "$HOME"; ls -A"#).await, ".local\n");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn an_old_or_silent_agent_is_not_set_up() {
    let stand = Stand::new("dash").await;
    // The last one never ends. The search does, after the five seconds that it gives.
    stand
        .sh(r#"agent claude '2.1.334 (Claude Code)'; agent codex 'no idea'
            printf '#!/bin/sh\nsleep 1000\n' >"$HOME/.local/bin/qwen"; chmod 755 "$HOME/.local/bin/qwen"
            mkdir -p "$HOME/bin" "$HOME/.nvm/versions/node/v20.1.0/bin" "$HOME/.nvm/versions/node/v26.1.0/bin"
            agent agy 1.6.6; mv "$HOME/.local/bin/agy" "$HOME/bin/agy"; agent agy 1.5.29
            agent opencode 'opencode v2.7.0'
            mv "$HOME/.local/bin/opencode" "$HOME/.nvm/versions/node/v26.1.0/bin/opencode"
            agent opencode 1.19.6
            mv "$HOME/.local/bin/opencode" "$HOME/.nvm/versions/node/v20.1.0/bin/opencode"
            touch -d '1 year ago' "$HOME/.nvm/versions/node/v20.1.0""#)
        .await;
    let rows = stand.rows(Goal::SetUp).await;
    for (agent, refused) in [
        (Agent::Claude, Some(Refused::TooOld)),
        (Agent::Codex, Some(Refused::NoVersion)),
        (Agent::Qwen, Some(Refused::NoVersion)),
        // Nobody knows which of the two a person starts.
        (Agent::Antigravity, Some(Refused::TooOld)),
        // But an old version of node keeps old agents for ever.
        (Agent::OpenCode, None),
    ] {
        let [row] = rows
            .iter()
            .filter(|row| row.agent == agent)
            .collect::<Vec<_>>()[..]
        else {
            panic!("{rows:?}");
        };
        match (&row.state, refused) {
            (State::Refused(state), Some(refused)) => assert_eq!(*state, refused, "{agent:?}"),
            (State::Known { setup, .. }, None) => assert_eq!(*setup, Setup::NotSetUp),
            other => panic!("{agent:?} {other:?}"),
        }
    }
}

/// A script that starts the agent gives it another folder.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_folder_of_a_running_agent_is_found() {
    for shell in SHELLS {
        let stand = Stand::of(shell, "mrx-fish").await;
        stand
            .sh(r#"mkdir -p "$HOME/second" "$HOME/xdg/opencode" "$HOME/.claude" "$HOME/typed"
                for name in claude opencode; do cp /bin/bash "$d/$name"; done
                # Codex by node: that says a version, too, but its own one.
                cp /bin/bash "$d/node"; ln -s node "$d/codex"; mkdir "$HOME/cx"
                wait='while :; do sleep 0.5; done'
                CODEX_HOME="$HOME/cx" "$d/codex" -c "$wait" >/dev/null 2>&1 & echo $! >"$d/pids"
                KEY=hunter2 CLAUDE_CONFIG_DIR="$HOME/second" "$d/claude" -c "$wait" >/dev/null 2>&1 & echo $! >>"$d/pids"
                XDG_CONFIG_HOME="$HOME/xdg" "$d/opencode" -c "$wait" >/dev/null 2>&1 & echo $! >>"$d/pids"
                sleep 0.3"#)
            .await;
        let typed = [
            Place::new(Agent::Qwen, "~/typed/").unwrap(),
            Place::new(Agent::Claude, "~/second").unwrap(),
            // Only ends like the first one.
            Place::new(Agent::Qwen, "/srv/other/typed").unwrap(),
        ];
        let found = stand.try_find(&typed).await.unwrap();
        stand.sh(r#"kill $(cat "$d/pids")"#).await;
        // Their programs are in no folder where the search looks.
        for found in &found.agents {
            let path = found.program.as_ref().map(|program| program.path.as_str());
            let end = match found.agent {
                Agent::Claude => Some("/claude"),
                Agent::OpenCode => Some("/opencode"),
                _ => None,
            };
            let name = path.map(|path| &path[path.rfind('/').unwrap()..]);
            assert_eq!(name, end, "{shell}");
        }
        let home = stand.home();
        for (place, name) in typed.iter().zip(["typed", "second"]) {
            let agents = found
                .agents
                .iter()
                .filter(|found| found.agent == place.agent);
            let folders = agents.map(|agent| agent.folder.as_str());
            let named: Vec<_> = folders
                .filter(|folder| found.is_at(place, folder))
                .collect();
            assert_eq!(named, [format!("{home}/{name}")], "{shell}");
        }
        let folders = found.agents.iter().filter_map(|found| {
            let folder = found.folder.strip_prefix(&home)?;
            Some((found.agent, folder))
        });
        let mut folders: Vec<_> = folders.collect();
        folders.sort_by_key(|(_, folder)| *folder);
        let expected = [
            (Agent::Claude, "/.claude"),
            (Agent::Codex, "/cx"),
            (Agent::Claude, "/second"),
            (Agent::Qwen, "/typed"),
            (Agent::OpenCode, "/xdg/opencode"),
        ];
        assert_eq!(folders, expected, "{shell}");
    }
    for folder in ["", "typed", "~", "~other/x", "/a\nb"] {
        assert!(Place::new(Agent::Qwen, folder).is_none(), "{folder}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_server_without_what_we_need_says_what_it_is() {
    let stand = Stand::new("busybox sh").await;
    stand.sh(r#"rm "$d/bb/awk""#).await;
    // The usual folders of the server still have one.
    assert!(stand.try_find(&[]).await.is_ok());
    for (fake, problem) in [
        ("uname 'echo Darwin'", SetupProblem::NotLinux),
        ("uname 'exit 1'", SetupProblem::NotLinux),
    ] {
        stand
            .sh(&format!(
                r#"fake() {{ printf '#!/bin/sh\n%s\n' "$2" >"$d/fake/$1"; chmod 755 "$d/fake/$1"; }}; fake {fake}"#
            ))
            .await;
        assert_eq!(stand.try_find(&[]).await.unwrap_err(), problem);
    }
}
