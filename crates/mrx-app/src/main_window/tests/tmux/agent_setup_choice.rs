//! What the person has chosen stays chosen, and nothing else is.

use mrx_core::Agent;

use super::agent_host::*;
use super::*;

#[gpui_kit::test]
async fn a_file_without_a_tick_stays(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude, Agent::Codex]);
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    assert_eq!(fixture.button_label("setup-write", cx), "Set up (3 files)");
    fixture.click_row(0, cx);
    assert_eq!(fixture.button_label("setup-write", cx), "Set up (2 files)");
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(script.contains("'/home/ann/.codex/hooks.json'"));
    assert!(!script.contains("/.claude/settings.json'"));
    wire.say(&|n| Ok(written(n, &["W0:DONE"])), cx);
    host.found(&wire, cx);
    assert!(!fixture.is_row_ticked(0, cx), "the choice stays");

    // Also if nobody can look for a while, and after a change with an open end.
    let fail = |times, cx: &mut TestAppContext| {
        for _ in 0..times {
            wire.say(&|_| Err(ExecError::Lost), cx);
            assert!(!fixture.has("setup-write", cx));
            fixture.click("setup-look", cx);
        }
    };
    fixture.click("setup-look", cx);
    fail(2, cx);
    host.found(&wire, cx);
    assert!(!fixture.is_row_ticked(0, cx) && fixture.is_row_ticked(1, cx));
    fixture.choose("setup-write", cx);
    wire.say(&|_| Err(ExecError::Lost), cx);
    fail(1, cx);
    host.found(&wire, cx);
    assert!(!fixture.is_row_ticked(0, cx) && fixture.is_row_ticked(1, cx));
    fixture.click_row(1, cx);
    assert!(fixture.texts(cx).contains(strings::NOTHING_CHANGES));
    assert!(fixture.is_set_up_off(cx));

    // Another goal is another choice, also while nothing is known.
    fixture.click("setup-look", cx);
    wire.say(&|_| Err(ExecError::Lost), cx);
    fixture.click("goal-remove", cx);
    fixture.click("goal-set-up", cx);
    fixture.click("setup-look", cx);
    host.found(&wire, cx);
    assert!(fixture.is_row_ticked(0, cx) && fixture.is_row_ticked(1, cx));
}

/// The changes on the screen are those of the folder that was typed last.
#[gpui_kit::test]
async fn another_folder_is_looked_at_anew(cx: &mut TestAppContext) {
    let mut host = Host::of(&[Agent::Claude, Agent::Codex]);
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    for bad in ["work", "~", "../x"] {
        fixture.replace_text("setup-folder", bad, cx);
        fixture.press_enter_later(cx);
        assert!(fixture.texts(cx).contains(strings::BAD_FOLDER), "{bad}");
        assert_eq!(wire.polls(), 0, "{bad}");
    }
    for name in [".claude-work", ".claude-home"] {
        fixture.replace_text("setup-folder", &format!("~/{name}"), cx);
        fixture.press_enter_later(cx);
        assert!(
            next_script(&wire).contains(&format!("'~/{name}'")),
            "{name}"
        );
        // The first one only ends like it.
        for home in ["/srv/other", "/home/ann"] {
            let mut other = Settings::new(Agent::Claude);
            other.folder = format!("{home}/{name}");
            host.all.push(other);
        }
        host.found(&wire, cx);
        assert!(!fixture.has("setup-folder-problem", cx));
        let last = host.all.len() - 1;
        for (index, of) in host.all.iter().enumerate() {
            let is_meant = index == last || of.agent == Agent::Codex;
            assert_eq!(
                fixture.is_row_ticked(index, cx),
                is_meant,
                "{name}: {index}"
            );
        }
    }
    fixture.click("setup-write", cx);
    assert_eq!(wire.polls(), 0, "nobody can have read it");
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(script.contains("/.claude-home/settings.json'"));
    assert!(!script.contains("/.claude-work/") && !script.contains("/.claude/"));
    assert!(!script.contains("/srv/other/"));
}
