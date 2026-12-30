//! The window that sets up agents. Their settings have the keys of the person in them.

use mrx_core::Agent;

use super::super::tmux::agent_host::{Host, is_change, is_search, written};
use super::super::tmux::mark_in;
use super::super::*;
use super::SECRET;
use super::window::{texts, wait_for};

/// None: the script is for something else.
pub fn answer(script: &str) -> Option<mrx_ssh::ExecOutput> {
    let n = mark_in(script);
    if is_change(script) {
        return Some(written(&n, &["W0:FAILED"]));
    }
    is_search(script).then(|| {
        let mut host = Host::of(&[Agent::Claude, Agent::Codex]);
        host.all[0].text = Some(format!("{{\"key\": \"{SECRET}\"}}\n"));
        // What cannot be read must not be told either.
        host.all[1].text = Some(format!("{{{SECRET}"));
        host.output(&n)
    })
}

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    wait_for("no agents", fixture, cx, |cx| {
        fixture.has("setup-write", cx)
    });
    texts("agent setup", fixture, cx);
    fixture.choose("setup-write", cx);
    wait_for("no end", fixture, cx, |cx| {
        fixture.has("setup-write", cx) && !fixture.has("setup-progress", cx)
    });
    assert!(texts("agent setup", fixture, cx).contains("could not write the file"));
    crate::double_click::let_time_pass();
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
    texts("agent setup", fixture, cx);
}
