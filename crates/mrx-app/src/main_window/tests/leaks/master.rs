//! The data of the last start with a master password, which is the same one. What is remembered of
//! sessions of tmux has the password in it here: that may be only in the vault.

use std::collections::BTreeMap;

use mrx_core::{Agent, Command, NodeId, SavedSession, SavedTab, SecretKind};

use super::super::tmux::billing;
use super::super::*;
use super::server::Server;
use super::window::{keep, open_folder, texts, wait_for};
use super::{SECRET, VAULT};
use crate::settings::Kind;

pub async fn run(data: &BTreeMap<String, Vec<u8>>, server: &Server, cx: &mut TestAppContext) {
    let fixture = open_folder(keep(VAULT, data), cx).await;
    let id = fixture.document(cx, |all| all.tree.find("web-01")[0]);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert!(saved.is_some_and(|saved| saved == SECRET));
    remember(id, &fixture, cx);
    turn_on(&fixture, cx);
    // From here on nothing prints the window: the names of tabs are on it.
    fixture.open_session(id, gone(server.port), cx);
    wait_for_the_end(&fixture, cx);
    let name = "renamed".to_owned();
    fixture.run(Command::Rename { id, name }, cx);
    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);

    let fixture = open_folder(dir, cx).await;
    texts("master", &fixture, cx);
    fixture.enter(SECRET, cx);
    fixture.wait_for_an_answer(cx);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert!(saved.is_some_and(|saved| saved == SECRET));
    // It was all there to be found.
    let session = fixture.document(cx, |all| all.session.clone());
    assert!(session.folders[&id] == [SECRET]);
    assert!(session.launch[&Agent::Claude] == SECRET);
    let is_gone =
        |tab: &SavedTab| matches!(tab, SavedTab::Tmux { session, .. } if session.name == SECRET);
    assert!(session.tabs.iter().any(is_gone));
    fixture.quit(cx);
}

/// A folder and a command, in the open file at first.
fn remember(id: NodeId, fixture: &Fixture, cx: &mut TestAppContext) {
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| {
        workspace.remember_folder(id, SECRET.into(), cx);
        workspace.set_launch(Agent::Claude, Some(SECRET.into()), cx);
        workspace.save_session(cx);
    });
    let file = fixture.dir.path().join("session.json");
    let is_there = |_: &mut TestAppContext| {
        let content = std::fs::read(&file).unwrap_or_default();
        content
            .windows(SECRET.len())
            .filter(|part| *part == SECRET.as_bytes())
            .count()
            == 2
    };
    wait_for("nothing remembered", fixture, cx, is_there);
}

fn turn_on(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    fixture.type_into("master-new", SECRET, cx);
    fixture.type_into("master-again", "another password", cx);
    texts("master", fixture, cx);
    fixture.press("enter", cx);
    let shown = texts("master", fixture, cx);
    assert!(shown.contains(strings::PASSWORDS_DIFFER));
    fixture.type_into("master-new", SECRET, cx);
    fixture.type_into("master-again", SECRET, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx));
    texts("master", fixture, cx);
}

/// A session that the server does not have.
fn gone(port: u16) -> SavedSession {
    SavedSession {
        id: 99,
        name: SECRET.into(),
        ..billing(port)
    }
}

/// tmux has answered, and the tab stays.
fn wait_for_the_end(fixture: &Fixture, cx: &mut TestAppContext) {
    let start = Instant::now();
    while fixture.reasons(cx).is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "no answer of tmux"
        );
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}
