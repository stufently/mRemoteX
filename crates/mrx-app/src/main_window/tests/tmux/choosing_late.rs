//! What has changed on the way to the list of the sessions.

use mrx_core::Command;

use super::super::line::has_connection;
use super::choosing::{choosing, two};
use super::*;

/// The connection is one to another place, so nothing is typed there and nothing is chosen.
#[gpui_kit::test]
async fn no_answer_counts_for_another_account(cx: &mut TestAppContext) {
    let empty = Tmux::new(&[]);
    for (what, reason) in [
        ("the server", strings::SERVER_IS_GONE),
        ("the port", strings::ACCOUNT_CHANGED),
        ("the user", strings::ACCOUNT_CHANGED),
    ] {
        for answer in ["none yet", "no sessions", "an error", "two sessions"] {
            let what = format!("{what}, {answer}");
            let (fixture, id, server, wire) = choosing(cx).await;
            has_connection(&server);
            match reason {
                strings::SERVER_IS_GONE => drop(fixture.run(Command::Remove { id }, cx)),
                _ if what.contains("port") => fixture.set(id, cx, |own| own.port = Some(1)),
                _ => fixture.set(id, cx, |own| own.user = Some("root".into())),
            };
            match answer {
                "none yet" => fixture.look_twice(cx),
                "no sessions" => wire.find(&empty, cx),
                "an error" => wire.answer(Err(ExecError::Timeout), cx),
                _ => wire.find(&two(), cx),
            }
            assert_eq!(fixture.reasons(cx), [reason], "{what}");
            assert!(wire.closed.get(), "{what}");
            assert_eq!((wire.shells.get(), wire.programs()), (0, 0), "{what}");
            fixture.wait(Duration::from_secs(5), cx);
            assert!(!fixture.has_dialog(cx), "{what}");
            assert!(!has_connection(&server), "{what}");
            assert_eq!(wire.sent(), "", "{what}");
        }
    }
}

/// A key of tmux has brought another session into the client since the last look at it.
#[gpui_kit::test]
async fn the_list_knows_where_the_clients_are(cx: &mut TestAppContext) {
    let now = Tmux {
        clients: vec![(4711, 7)],
        ..two()
    };
    for (choice, is_open) in [("billing", false), ("invoices, open", true)] {
        let (fixture, _, _server, first) = shown(cx).await;
        fixture.main.read_with(cx, |main, _| {
            main.tabs.iter().next().unwrap().shows_client(4711);
        });
        fixture.show_sessions_first(cx);
        fixture.double_click_row("web-01", cx);
        let wire = fixture.wire(1, cx);
        fixture.event(1, SessionEvent::LoggedIn, cx);
        assert_eq!(
            fixture.titles(cx),
            ["billing", "web-01"],
            "nobody has seen it"
        );
        wire.find(&now, cx);
        fixture.look_twice(cx);
        assert_eq!(fixture.titles(cx), ["invoices", "web-01"]);
        assert_eq!(fixture.offered(cx)[..2], ["billing", "invoices, open"]);
        crate::double_click::let_time_pass();
        fixture.pick(choice, cx);
        assert_eq!(wire.closed.get(), is_open, "{choice}");
        assert!(!first.closed.get(), "{choice}");
        let titles: &[&str] = match is_open {
            true => &["invoices"],
            false => &["invoices", "billing"],
        };
        assert_eq!(fixture.titles(cx), titles, "{choice}");
        assert_eq!(fixture.active(cx), Some(titles.len() - 1), "{choice}");
        assert_eq!(wire.polls(), usize::from(!is_open), "{choice}");
    }
}
