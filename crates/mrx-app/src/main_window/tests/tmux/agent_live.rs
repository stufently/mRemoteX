//! The window against a server with sshd and tmux, from the search to the last file. The agents there
//! only have the names of the real ones.

use mrx_core::Command;
use mrx_ssh::ExecLimits;
use mrx_tmux::Script;
use mrx_tmux::watch::Rows;

use super::super::leaks::window::{open_folder, wait_for};
use super::listed::PAUSE;
use super::*;

/// Claude runs the hooks that stand in its settings, as the real one does.
const AGENTS: &str = r#"
mkdir -p .local/bin .claude .codex .config/opencode
for agent in 'codex:codex-cli 0.180.0' agy:1.6.6 qwen:0.35.0 'opencode:opencode v2.7.0'; do
  printf '#!/bin/sh\necho "%s"\n' "${agent#*:}" >".local/bin/${agent%%:*}"
done
cat >.local/bin/claude <<'END'
#!/bin/sh
[ "$1" != --version ] || { echo '2.1.358 (Claude Code)'; exit; }
for word in start prompt; do
  hook=$(sed -n 's/.*"command": "\(.*claude '$word'\)", "timeout.*/\1/p' .claude/settings.json |
    head -n 1 | sed 's/\\"/"/g')
  echo '{}' | sh -c "$hook"
done
sleep 600
END
chmod 755 .local/bin/*
printf '{\r\n  "key": "sk-somebody-else",\r\n  "hooks": {"Stop": []}}' >.claude/settings.json
printf '{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "true"}]}]}}\n' >.codex/hooks.json
chmod 640 .claude/settings.json
"#;
/// Every file with its rights and its bytes. The copies stay, and tell what was there.
const FILES: &str = r#"
find .local .claude .codex .config .gemini .qwen .mremotex ! -name '*.mremotex-*' 2>/dev/null | sort |
  while read -r file; do
    stat -c '%n %a' "$file"
    [ -d "$file" ] || sha256sum "$file"
  done
"#;

/// Runs a script of the test itself, in the home of the user.
fn sh(fixture: &Fixture, id: NodeId, script: &str, cx: &mut TestAppContext) -> String {
    let script = Script {
        command: "/bin/sh",
        stdin: format!("cd\n{script}\necho the end\n").into(),
    };
    let limits = ExecLimits {
        time: Duration::from_secs(20),
        bytes: 1024 * 1024,
    };
    let sessions = fixture.sessions(cx);
    let mut printed = sessions.update(cx, |sessions, cx| {
        let account = sessions.account(id).unwrap().clone();
        sessions.run(id, &account, script, limits, cx)
    });
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if let Ok(printed) = printed.try_recv() {
            let text = String::from_utf8(printed.unwrap().to_vec()).unwrap();
            return text.strip_suffix("the end\n").expect("no end").to_owned();
        }
        assert!(start.elapsed() < Duration::from_secs(30), "no answer");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What the tree knows about the agent in the session "work".
fn status(fixture: &Fixture, id: NodeId, cx: &mut TestAppContext) -> String {
    fixture.wait(PAUSE, cx);
    let key = fixture.sessions(cx).read_with(cx, |sessions, _| {
        let Rows::Live(all) = sessions.rows(id) else {
            return None;
        };
        let work = all.iter().find(|session| session.name == "work");
        work.map(|session| session.key)
    });
    let Some(key) = key else {
        return String::new();
    };
    let agents = fixture.agents(cx);
    agents.read_with(cx, |agents, _| {
        let found = agents.of_session(id, &key);
        found
            .iter()
            .map(|agent| format!("{:?}", agent.sign))
            .collect()
    })
}

fn wait_for_files(fixture: &Fixture, cx: &mut TestAppContext) {
    wait_for("the window does not get ready", fixture, cx, |cx| {
        fixture.has("setup-write", cx) && !fixture.has("setup-progress", cx)
    });
}

#[gpui_kit::test]
#[ignore = "needs tests/fixture and the libraries of a window"]
async fn a_server_is_set_up_and_cleaned_again(cx: &mut TestAppContext) {
    let host = std::env::var("MRX_FIXTURE_HOST").expect("run it against tests/fixture");
    let password = std::env::var("MRX_FIXTURE_PASSWORD").unwrap();
    let fixture = open_folder(tempfile::tempdir().unwrap(), cx).await;
    fixture.make_tall(cx);
    let id = fixture.here(None, "web-01", 2222, cx);
    fixture.run(Command::SetHost { id, host }, cx);
    fixture.set(id, cx, |own| own.user = Some("mrx".into()));
    fixture.save_password(id, &password, cx);
    fixture.double_click_row("web-01", cx);
    wait_for("no key", &fixture, cx, |cx| fixture.has("key-trust", cx));
    fixture.choose("key-trust", cx);
    wait_for("no login", &fixture, cx, |cx| {
        fixture.state(0, cx) == "connected"
    });
    sh(&fixture, id, AGENTS, cx);
    let before = sh(&fixture, id, FILES, cx);

    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    wait_for_files(&fixture, cx);
    let texts = fixture.texts(cx);
    assert!(!texts.contains("somebody-else"));
    assert_eq!(
        fixture.button_label("setup-write", cx),
        "Set up (6 files)",
        "{texts}"
    );
    assert_eq!(
        sh(&fixture, id, FILES, cx),
        before,
        "the search has changed something"
    );
    fixture.choose("setup-write", cx);
    wait_for_files(&fixture, cx);
    let texts = fixture.texts(cx);
    for agent in ["Claude", "Codex", "Antigravity", "Qwen", "OpenCode"] {
        assert!(texts.contains(&format!("{agent} is set up.")), "{texts}");
    }
    let during = sh(&fixture, id, FILES, cx);
    assert!(during.contains(".mremotex/agent-status.sh 700"), "{during}");

    sh(
        &fixture,
        id,
        "tmux new-session -d -s work \"exec bash -c 'exec -a claude sh .local/bin/claude'\"",
        cx,
    );
    wait_for("no status", &fixture, cx, |cx| {
        status(&fixture, id, cx).contains("Working")
    });

    fixture.click("goal-remove", cx);
    assert_eq!(fixture.button_label("setup-write", cx), "Remove (6 files)");
    fixture.choose("setup-write", cx);
    wait_for_files(&fixture, cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains(&strings::script_gone()), "{texts}");
    let option = "tmux list-panes -a -F '#{@mremotex_status}'";
    assert_eq!(
        sh(&fixture, id, option, cx).trim(),
        "",
        "the pane keeps its state"
    );
    assert_eq!(sh(&fixture, id, FILES, cx), before);
    let copies = "cat .claude/settings.json.mremotex-* | head -c 40";
    assert!(sh(&fixture, id, copies, cx).contains("sk-somebody-else"));
}
