//! The window that sets up the status of agents: what it shows, and that nothing happens before
//! its button.

use mrx_agent::hook::script;
use mrx_core::Agent;

use super::agent_host::*;
use super::listed::{PAUSE, listed};
use super::*;
use crate::double_click::let_time_pass;

impl Fixture {
    pub fn is_set_up_off(&self, cx: &mut TestAppContext) -> bool {
        self.is_off("setup-write", cx)
    }

    /// What the button says.
    pub fn button_label(&self, id: &'static str, cx: &mut TestAppContext) -> String {
        self.frame(cx);
        self.window(cx, |window, _| {
            window.find(id).label().unwrap_or_default().to_owned()
        })
    }

    pub fn click_row(&self, index: usize, cx: &mut TestAppContext) {
        self.frame(cx);
        self.window(cx, |window, cx| window.click(("setup-row", index), cx));
    }

    pub fn is_row_ticked(&self, index: usize, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        self.window(cx, |window, _| {
            window.find(("setup-row", index)).checked().unwrap()
        })
    }
}

#[gpui_kit::test]
async fn nothing_is_written_before_the_button(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude, Agent::OpenCode]);
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    let texts = fixture.texts(cx);
    for text in [
        "Agent status on web-01",
        "Claude: not set up",
        "/usr/bin/claude, version 2.1.358",
        "Folder: /home/ann/.claude",
        "File: /home/ann/.claude/settings.json",
        "settings.json.mremotex-<date>",
        "These lines are added",
    ] {
        assert!(texts.contains(text), "{text}\n\n{texts}");
    }
    assert!(!texts.contains(FOREIGN));
    assert_eq!(fixture.button_label("setup-write", cx), "Set up (3 files)");
    // The whole script is there, too.
    fixture.click("setup-changes", cx);
    fixture.press("end", cx);
    let last = script::TEXT.lines().last().unwrap();
    assert!(
        fixture
            .texts(cx)
            .lines()
            .any(|line| line.ends_with(last.trim_start()))
    );

    // The Enter or the click that has opened the window can still be on its way.
    fixture.press("enter", cx);
    fixture.click("setup-write", cx);
    for _ in 0..2 {
        let_time_pass();
        fixture.press("enter", cx);
    }
    fixture.click_row(0, cx);
    fixture.press_enter_later(cx);
    fixture.click_row(0, cx);
    fixture.click("setup-write", cx);
    assert_eq!(wire.polls(), 0, "something was sent");
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(is_change(&script) && script.contains("\nchange 1 opencode\n"));
}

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
    fixture.click_row(1, cx);
    assert!(fixture.texts(cx).contains(strings::NOTHING_CHANGES));
    assert!(fixture.is_set_up_off(cx));
}

/// The search and the change wait for a poll, and a poll waits for them.
#[gpui_kit::test]
async fn one_command_at_a_time(cx: &mut TestAppContext) {
    let tmux = Tmux::new(&[(3, "billing")]);
    let (fixture, id, _server, wire) = listed(&tmux, cx).await;
    fixture.make_tall(cx);
    fixture.wait(PAUSE, cx);
    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    assert!(!is_search(&next_script(&wire)), "the poll is still out");
    wire.find(&tmux, cx);
    let host = Host::of(&[Agent::Claude]);
    fixture.wait(PAUSE * 3, cx);
    host.found(&wire, cx);
    // The poll that has waited.
    wire.find(&tmux, cx);
    fixture.choose("setup-write", cx);
    // As long as a change can take.
    for _ in 0..20 {
        fixture.wait(PAUSE, cx);
        assert!(is_change(&next_script(&wire)));
    }
    let is_live = |sessions: &crate::tmux::Sessions, _: &gpui_kit::App| matches!(sessions.rows(id), mrx_tmux::watch::Rows::Live(all) if all.len() == 1);
    assert!(fixture.sessions(cx).read_with(cx, is_live));
    wire.say(&|n| Ok(written(n, &["W0:DONE"])), cx);
    while !is_search(&next_script(&wire)) {
        wire.find(&tmux, cx);
    }
    host.with_all().found(&wire, cx);
    assert!(fixture.has_row("billing", cx));
}

/// Not in the middle of a change, and not without a word about it.
#[gpui_kit::test]
async fn the_window_waits_for_a_change(cx: &mut TestAppContext) {
    // A button that looks disabled can still have the keyboard.
    for id in ["setup-close", "setup-write"] {
        let host = Host::of(&[Agent::Claude]);
        let (fixture, _, _server, wire) = setting_up(&host, cx).await;
        let has_keyboard = |cx: &mut TestAppContext| {
            fixture.frame(cx);
            fixture.window(cx, |window, _| window.find(id).focused() == Some(true))
        };
        for _ in 0..20 {
            if !has_keyboard(cx) {
                fixture.press("tab", cx);
            }
        }
        fixture.choose("setup-write", cx);
        assert!(has_keyboard(cx), "{id}");
        fixture.press_enter_later(cx);
        fixture.press("escape", cx);
        fixture.click("setup-close", cx);
        assert!(fixture.has("setup-progress", cx) && fixture.is_set_up_off(cx));
        assert!(!fixture.close(cx), "the program would close");
        wire.say(&|n| Ok(written(n, &["W0:DONE"])), cx);
        host.with_all().found(&wire, cx);
        let_time_pass();
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx));
    }
}

#[gpui_kit::test]
async fn a_closed_window_forgets_the_settings(cx: &mut TestAppContext) {
    let ids = ["setup-close", "close"];
    for (id, is_end_open) in ids.iter().flat_map(|id| [(*id, false), (*id, true)]) {
        let host = Host::of(&[Agent::Claude]);
        let (fixture, _, _server, wire) = setting_up(&host, cx).await;
        let setup = crate::agent_setup::last().upgrade().unwrap();
        if is_end_open {
            fixture.choose("setup-write", cx);
            wire.say(&|_| Err(ExecError::Lost), cx);
            wire.say(&|_| Err(ExecError::Lost), cx);
        }
        assert!(!setup.read_with(cx, |setup, _| setup.is_empty()));
        fixture.choose(id, cx);
        assert!(setup.read_with(cx, |setup, _| setup.is_empty()), "{id}");
    }
}

/// Without a connection there is nothing to ask.
#[gpui_kit::test]
async fn the_menu_needs_a_connection(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    assert!(!fixture.has("agent-setup", cx));

    // The server is known, but its only connection is lost.
    let (fixture, _, _server, _) = listed(&Tmux::new(&[(3, "billing")]), cx).await;
    fixture.lose(0, cx);
    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    assert!(!fixture.has("agent-setup", cx));
}
