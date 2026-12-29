//! The end of one session can be the end of all.

use super::listed::listed;
use super::*;

const TWO: [(u32, &str); 2] = [(3, "billing"), (7, "invoices")];

/// With exit-unattached tmux ends as soon as no client shows a session.
#[gpui_kit::test]
async fn the_question_says_when_all_sessions_can_end(cx: &mut TestAppContext) {
    let both: &[_] = &[99, 98];
    for (exit_unattached, sessions, clients, ended, warns) in [
        ("on", &TWO[..], &[7][..], "invoices, in use", true),
        ("on", &TWO, &[7, 7], "invoices, in use", true),
        ("off", &TWO, &[7], "invoices, in use", false),
        // tmux did not say it.
        ("", &TWO, &[7], "invoices, in use", false),
        // Somebody still shows the other one.
        ("on", &TWO, &[7], "billing", false),
        ("on", &TWO, &[3, 7], "invoices, in use", false),
        // One of the two others is enough.
        (
            "on",
            &[(3, "billing"), (5, "logs"), (7, "invoices")],
            &[3, 7],
            "invoices, in use",
            false,
        ),
        // There is no other one.
        ("on", &TWO[1..], &[7], "invoices, in use", false),
    ] {
        let tmux = Tmux {
            exit_unattached,
            clients: both.iter().copied().zip(clients.iter().copied()).collect(),
            ..Tmux::new(sessions)
        };
        let (fixture, _, _server, _wire) = listed(&tmux, cx).await;
        fixture.choose_in_menu(ended, strings::END_SESSION, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains("End the session"), "{texts}");
        let is_warned = texts.contains("This can end all other sessions too");
        assert_eq!(is_warned, warns, "{exit_unattached}, {clients:?}, {ended}");
    }
}
