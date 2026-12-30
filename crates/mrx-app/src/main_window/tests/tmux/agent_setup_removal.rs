//! The way back: what goes, what stays and what the window says about it.

use mrx_core::Agent;

use super::agent_host::*;
use super::*;

#[gpui_kit::test]
async fn everything_can_be_removed(cx: &mut TestAppContext) {
    let mut host = Host::of(&[Agent::Claude, Agent::Codex]).with_all();
    // Its program is gone, and its entries are still there.
    host.all[1].version = None;
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    assert!(!fixture.texts(cx).contains("Codex:"));
    assert!(fixture.is_set_up_off(cx));
    fixture.click("goal-remove", cx);
    assert_eq!(fixture.button_label("setup-write", cx), "Remove (3 files)");
    let texts = fixture.texts(cx);
    assert!(texts.contains("Codex:") && texts.contains(strings::LINES_GO));
    assert!(texts.contains(strings::SCRIPT_GOES));
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(script.contains("\nremove_script ") && script.contains("\nforget 'claude codex "));
    wire.say(&|n| Ok(written(n, &["W0:DONE", "W1:DONE"])), cx);
    for settings in &mut host.all {
        settings.remove();
    }
    host.script = None;
    host.found(&wire, cx);
    let texts = fixture.texts(cx);
    for text in [
        "Claude: the entries are gone.",
        "Codex: the entries are gone.",
        "agent-status.sh is gone.",
    ] {
        assert!(texts.contains(text), "{text}\n\n{texts}");
    }
    assert!(fixture.is_set_up_off(cx));
}

/// Something has written the file in the last moment.
#[gpui_kit::test]
async fn a_removal_can_leave_a_copy(cx: &mut TestAppContext) {
    // The files win.
    for answer in ["W0:CHANGED", "W0:DONE"] {
        let mut host = Host::of(&[Agent::Claude]).with_all();
        let (fixture, _, _server, wire) = setting_up(&host, cx).await;
        fixture.click("goal-remove", cx);
        fixture.choose("setup-write", cx);
        wire.say(&|n| Ok(written(n, &[answer])), cx);
        let text = host.all[0].text.take().unwrap();
        host.all[0].text = Some(format!("{text}\n"));
        host.found(&wire, cx);
        let texts = fixture.texts(cx);
        for text in [
            "the file is another one now",
            "in settings.json.mremotex-<date>.",
            &strings::script_stays(),
        ] {
            assert!(texts.contains(text), "{answer}: {text}\n\n{texts}");
        }
    }
}

/// Another agent still needs the script, and only the removed one leaves the panes. Claude has two
/// folders, and keeps the entries in one of them.
#[gpui_kit::test]
async fn one_agent_can_go_alone(cx: &mut TestAppContext) {
    let mut host = Host::of(&[Agent::Claude, Agent::Codex, Agent::Claude]);
    host.all[2].folder = "/home/ann/.claude-work".into();
    let (fixture, _, _server, wire) = setting_up(&host.with_all(), cx).await;
    fixture.click("goal-remove", cx);
    fixture.click_row(0, cx);
    assert_eq!(fixture.button_label("setup-write", cx), "Remove (2 files)");
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(!script.contains("\nremove_script ") && script.contains("\nforget 'codex' "));
    wire.say(&|n| Ok(written(n, &["W0:DONE", "W1:DONE"])), cx);
}
