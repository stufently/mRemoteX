//! The window that sets up agents. Their settings have the keys of the person in them.

use mrx_agent_setup::find::{self, Place};
use mrx_agent_setup::{Goal, Row, rows};
use mrx_core::Agent;

use super::super::tmux::agent_host::{Host, is_change, is_search, written};
use super::super::tmux::mark_in;
use super::super::*;
use super::window::{texts, wait_for};
use super::{SECRET, tell};
use crate::tmux::new_mark;

/// The folder of Claude that the person names.
fn folder() -> String {
    format!("/srv/{SECRET}")
}

/// Claude has its settings there, behind a link.
fn host_with_folder() -> Host {
    let mut host = Host::of(&[Agent::Claude]);
    host.all[0].folder = folder();
    host.all[0].real = Some(format!("{}/real/settings.json", folder()));
    host
}

/// None: the script is for something else.
pub fn answer(script: &str) -> Option<mrx_ssh::ExecOutput> {
    let n = mark_in(script);
    if is_change(script) {
        return Some(written(&n, &["W0:FAILED"]));
    }
    is_search(script).then(|| {
        if script.contains(&folder()) {
            return host_with_folder().output(&n);
        }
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

/// The window shows paths, so only what goes elsewhere counts: nothing here prints it.
pub fn in_a_folder(fixture: &Fixture, cx: &mut TestAppContext) {
    let is_ready = |cx: &mut TestAppContext| {
        fixture.has("setup-write", cx) && !fixture.has("setup-progress", cx)
    };
    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    wait_for("no agents", fixture, cx, is_ready);
    fixture.replace_text("setup-folder", &folder(), cx);
    fixture.click("setup-look-there", cx);
    wait_for("no folder", fixture, cx, is_ready);
    assert!(fixture.texts(cx).contains(&folder()));
    fixture.choose("setup-write", cx);
    wait_for("no end", fixture, cx, is_ready);
    let texts = fixture.texts(cx);
    assert!(texts.contains(&folder()) && texts.contains("could not write the file"));
    crate::double_click::let_time_pass();
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));

    let mark = new_mark().unwrap();
    let answer = host_with_folder().output(mark.as_str()).stdout.to_vec();
    // The program can stand in such a folder, too.
    let answer = String::from_utf8(answer).unwrap();
    let answer = answer.replace("/usr/bin", &folder()).into_bytes();
    let found = find::read(&mark, answer.into()).unwrap();
    assert!(found.agents[0].folder == folder());
    let steps = rows(&found, Goal::SetUp)
        .into_iter()
        .filter_map(Row::into_step);
    let steps: Vec<_> = steps.collect();
    assert_eq!(steps.len(), 1);
    let place = Place::new(Agent::Claude, &folder());
    tell("agent folder", format!("{found:?} {steps:?} {place:?}"));
}
