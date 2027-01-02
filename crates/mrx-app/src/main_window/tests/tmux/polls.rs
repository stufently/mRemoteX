//! Which connections the list of the sessions uses, and what its answers do to the tabs.

use mrx_core::{Command, SavedTab};

use super::listed::{PAUSE, listed};
use super::*;

const TWO: [(u32, &str); 2] = [(3, "billing"), (7, "invoices")];

#[gpui_kit::test]
async fn only_tabs_from_the_tree_are_asked(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.quick("connect", port, cx);
    let quick = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.wait(PAUSE, cx);
    assert_eq!(quick.polls(), 0);

    let id = fixture.here(None, "web-01", port, cx);
    let first = fixture.shell(id, cx);
    let second = fixture.shell(id, cx);
    assert_eq!((first.polls(), second.polls()), (1, 0));
    first.find(&Tmux::new(&TWO), cx);
    fixture.wait(PAUSE - Duration::from_millis(1), cx);
    assert_eq!(first.polls() + second.polls(), 0);
    fixture.wait(Duration::from_millis(1), cx);
    assert_eq!(first.polls() + second.polls(), 1, "one for the server");
    assert_eq!(quick.polls(), 0);
}

#[gpui_kit::test]
async fn a_tab_closed_during_a_poll_leaves_it_to_another_one(cx: &mut TestAppContext) {
    let (fixture, id, _server, first) = listed(&Tmux::new(&TWO), cx).await;
    let second = fixture.shell(id, cx);
    fixture.wait(PAUSE, cx);
    assert_eq!((first.polls(), second.polls()), (1, 0));
    fixture.close_tab(0, cx);
    assert_eq!(second.polls(), 1);
    // It comes too late.
    first.find(&Tmux::new(&[]), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing", "invoices"]);
    second.find(&Tmux::new(&TWO[..1]), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing"]);
}

/// `switch-client` brings another session into the same client.
#[gpui_kit::test]
async fn a_tab_follows_its_client(cx: &mut TestAppContext) {
    let here = Tmux::new(&TWO);
    let there = Tmux {
        clients: vec![(99, 3), (4711, 7)],
        ..Tmux::new(&TWO)
    };
    let (fixture, _, _server, wire) = listed(&here, cx).await;
    fixture.client("billing", 4711, &here, cx);
    let saved = |cx: &mut TestAppContext| {
        fixture.document(cx, |all| match &all.session.tabs[1] {
            SavedTab::Tmux { session, .. } => (session.id, session.name.clone()),
            _ => panic!("no session"),
        })
    };
    // Another tmux: the process with this number is somebody else.
    fixture.wait(PAUSE, cx);
    wire.find(
        &Tmux {
            start: 1_798_300_777,
            ..there.clone()
        },
        cx,
    );
    assert_eq!(saved(cx), (3, "billing".into()));
    fixture.wait(PAUSE, cx);
    wire.find(&there, cx);
    assert_eq!(saved(cx), (7, "invoices".into()));
    assert_eq!(fixture.titles(cx), ["web-01", "invoices"]);
    assert_eq!(
        fixture.rows(cx),
        ["web-01", "invoices, open", "billing, in use"]
    );
    // A double click goes to this tab.
    fixture.double_click_row("invoices, open", cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(1)));

    // The list of the clients is not there with every answer.
    fixture.wait(PAUSE, cx);
    wire.find(&here, cx);
    assert_eq!(saved(cx), (7, "invoices".into()));
}

/// Without the process of the client nobody knows that it shows another session.
#[gpui_kit::test]
async fn only_a_known_client_brings_another_session(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = shown(cx).await;
    let renamed = Tmux::new(&[(3, "invoices")]);
    let other = Tmux {
        created: renamed.created + 1,
        ..renamed.clone()
    };
    for (answer, name) in [(other, "billing"), (renamed, "invoices")] {
        fixture.wait(PAUSE, cx);
        wire.find(&answer, cx);
        assert_eq!(fixture.titles(cx), [name]);
        let created = fixture.document(cx, |all| match &all.session.tabs[0] {
            SavedTab::Tmux { session, .. } => session.created,
            _ => panic!("no session"),
        });
        assert_eq!(created, 1_798_300_100, "{name}");
    }
}

/// The numbers of the sessions mean nothing at another address or for another user.
#[gpui_kit::test]
async fn another_account_takes_the_rows_away(cx: &mut TestAppContext) {
    type Change = fn(&Fixture, [NodeId; 2], &mut TestAppContext);
    let changes: [(&str, Change); 4] = [
        ("address", |fixture, [_, id], cx| {
            let host = "127.0.0.2".to_owned();
            fixture.run(Command::SetHost { id, host }, cx);
        }),
        ("port", |fixture, [_, id], cx| {
            fixture.set(id, cx, |own| own.port = Some(1));
        }),
        ("user", |fixture, [_, id], cx| {
            fixture.set(id, cx, |own| own.user = Some("root".into()));
        }),
        ("user of the folder", |fixture, [folder, _], cx| {
            fixture.set(folder, cx, |own| own.user = Some("root".into()));
        }),
    ];
    for (what, change) in changes {
        let fixture = Fixture::new(cx).await;
        let (_server, port) = silent_server();
        let folder = fixture.folder(None, "EU", cx);
        fixture.double_click_row("EU", cx);
        fixture.set(folder, cx, |own| own.user = Some("admin".into()));
        let id = fixture.here(Some(folder), "web-01", port, cx);
        fixture.set(id, cx, |own| own.user = None);
        let old = fixture.shell(id, cx);
        old.find(&Tmux::new(&TWO), cx);
        assert_eq!(fixture.rows(cx).len(), 4);
        fixture.wait(PAUSE, cx);

        change(&fixture, [folder, id], cx);
        assert_eq!(fixture.rows(cx), ["EU", "web-01"], "{what}");
        old.find(&Tmux::new(&TWO), cx);
        fixture.wait(PAUSE * 2, cx);
        assert_eq!(fixture.rows(cx), ["EU", "web-01"], "{what}");
        assert_eq!(old.polls(), 0, "{what}");
        // The old tab is still there, but this one is logged in to the address of now.
        let new = fixture.shell(id, cx);
        assert_eq!((old.polls(), new.polls()), (0, 1), "{what}");
        new.find(&Tmux::new(&TWO[..1]), cx);
        assert_eq!(fixture.rows(cx), ["EU", "web-01", "billing"], "{what}");
    }
}

/// A server without tmux has no rows, and its menu says why.
#[gpui_kit::test]
async fn the_menu_says_why_there_are_no_sessions(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&Tmux::new(&TWO), cx).await;
    let menu = |cx: &mut TestAppContext| fixture.menu_of("web-01", cx);
    assert!(menu(cx).contains(&strings::NEW_SESSION.to_owned()));
    for (answer, reason) in [
        ("NOTMUX", "tmux is not installed on this server."),
        ("Vtmux 2.9a", "tmux on this server is older than 3.0."),
    ] {
        assert!(!menu(cx).contains(&reason.to_owned()));
        // The second one comes after the long pause.
        fixture.wait(PAUSE * 10, cx);
        let mark = wire.polls.borrow()[0].mark.clone();
        let output = ExecOutput {
            stdout: format!("{mark}BEGIN\n{mark}{answer}\n").into(),
            stderr: Vec::new(),
            status: Some(0),
        };
        wire.answer(Ok(output), cx);
        assert_eq!(fixture.rows(cx), ["web-01"]);
        assert!(menu(cx).contains(&reason.to_owned()));
    }
}
