//! The tabs of the last time connect by themselves after the start of the program.

use mrx_core::{Command, LoginChange, Props, SavedTab, SessionState};
use mrx_store::{Kdf, Part};

use super::super::files::{MASTER, ready, save_tree};
use super::super::line::has_connection;
use super::*;

/// Two servers with four tabs each and a master password. The tab with this number is active.
fn vault(ports: [u16; 2], active: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, mut document) = ready(dir.path());
    let mut run = |command| document.apply(command, LoginChange::Allow).unwrap();
    let mut tabs = Vec::new();
    for port in ports {
        let command = Command::AddServer {
            parent: None,
            name: "web".into(),
            host: "127.0.0.1".into(),
        };
        let id = run(command).unwrap();
        let props = Props {
            port: Some(port),
            user: Some("admin".into()),
            ..Props::default()
        };
        run(Command::SetProps { id, props });
        tabs.extend((1..=4).map(|number| SavedTab::Tmux {
            server: id,
            session: SavedSession {
                id: number,
                ..billing(port)
            },
        }));
    }
    save_tree(&mut store, &document);
    let session = SessionState {
        tabs,
        active: Some(active),
        ..SessionState::default()
    };
    store.save(Part::Session(session)).unwrap();
    let set = store.set_master_password_with(&MASTER.into(), &[], Kdf::MIN);
    assert!(set.is_ok());
    dir
}

#[gpui_kit::test]
async fn saved_sessions_connect_one_by_one(cx: &mut TestAppContext) {
    let [(first, one), (second, two)] = [silent_server(), silent_server()];
    let fixture = Fixture::with_folder(vault([one, two], 6), cx).await;
    fixture.wait(TICK * 10, cx);
    assert!(
        !has_connection(&first) && !has_connection(&second),
        "locked"
    );
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);

    let connecting = |cx: &mut TestAppContext| {
        let states = fixture.states(cx).into_iter().enumerate();
        let connecting = states.filter(|(_, state)| *state == "connecting");
        connecting.map(|(index, _)| index).collect::<Vec<_>>()
    };
    assert_eq!(connecting(cx), [0, 6], "the tab on the screen goes first");
    assert!(has_connection(&first) && has_connection(&second));
    assert!(!has_connection(&first) && !has_connection(&second));
    assert_eq!(fixture.active(cx), Some(6));
    let tmux = Tmux::new(&[(1, "a"), (3, "c")]);
    for (index, next) in [(6, vec![0, 4]), (0, vec![1, 4])] {
        let wire = fixture.wire(index, cx);
        fixture.event(index, SessionEvent::LoggedIn, cx);
        wire.find(&tmux, cx);
        fixture.event(index, SessionEvent::Connected, cx);
        assert_eq!(connecting(cx), next);
    }
    assert!(has_connection(&first) && has_connection(&second));
    fixture.event(4, SessionEvent::Failed(SshError::AuthFailed), cx);
    assert_eq!(connecting(cx), [1]);
    let states = fixture.states(cx);
    assert_eq!(states[4..], ["ended", "ended", "connected", "ended"]);
    assert_eq!(
        states[..4],
        ["connected", "connecting", "waiting", "waiting"]
    );
    assert!(!has_connection(&second));
}
