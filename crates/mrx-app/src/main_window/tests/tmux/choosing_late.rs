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
