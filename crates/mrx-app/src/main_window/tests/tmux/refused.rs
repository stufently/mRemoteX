//! A saved password that the server has refused does not go out a second time without a person.

use mrx_ssh::{LoginPrompt as _, LoginQuestion, Refused};

use super::super::asking::{code, password};
use super::super::line::has_connection;
use super::own::{NO_ROOM, forget_connection, with_password};
use super::*;

/// Another tab of the server has no room. Is there a login with nobody to answer?
fn sends_it_again(
    fixture: &Fixture,
    id: NodeId,
    server: &TcpListener,
    cx: &mut TestAppContext,
) -> bool {
    let tab = fixture.shell(id, cx);
    forget_connection(server);
    tab.answer(NO_ROOM, cx);
    has_connection(server)
}

/// The server can answer while the last tab closes, and then nobody listens any more.
#[gpui_kit::test]
async fn a_refusal_is_not_lost_with_its_connection(cx: &mut TestAppContext) {
    for what in ["only for the sessions", "a tab", "a tab of tmux"] {
        for is_late in [false, true] {
            let (fixture, id, server, tab) = with_password(Some("s3cret"), cx).await;
            let port = server.local_addr().unwrap().port();
            let verdict = match what {
                "only for the sessions" => {
                    tab.answer(NO_ROOM, cx);
                    let verdict = fixture.own_verdict(id, cx);
                    fixture.own_wire(id, cx);
                    verdict
                }
                _ => {
                    match what {
                        "a tab" => drop(fixture.open_server(id, cx)),
                        _ => fixture.open_session(id, billing(port), cx),
                    }
                    let verdict = fixture.tab_verdict(1, cx);
                    fixture.wire(1, cx);
                    verdict
                }
            };
            forget_connection(&server);
            if !is_late {
                verdict.refused();
            }
            while fixture.tabs(cx) > 0 {
                fixture.close_tab(0, cx);
            }
            if is_late {
                verdict.refused();
            }
            drop(verdict);
            let again = sends_it_again(&fixture, id, &server, cx);
            assert!(!again, "{what}, late: {is_late}");
        }
    }
}

/// Two servers of the tree can be the same one, with the same password.
#[gpui_kit::test]
async fn another_password_of_one_server_is_not_for_the_other(cx: &mut TestAppContext) {
    for from_folder in [false, true] {
        let fixture = Fixture::new(cx).await;
        let (server, port) = silent_server();
        let folder = fixture.folder(None, "EU", cx);
        let [first, second] =
            ["web-01", "web-02"].map(|name| fixture.here(Some(folder), name, port, cx));
        match from_folder {
            true => fixture.save_password(folder, "s3cret", cx),
            false => {
                fixture.save_password(first, "s3cret", cx);
                fixture.save_password(second, "s3cret", cx);
            }
        }
        fixture.open_server(first, cx);
        forget_connection(&server);
        fixture.tab_verdict(0, cx).refused();
        fixture.close_tab(0, cx);

        fixture.save_password(first, "0ther", cx);
        let again = sends_it_again(&fixture, second, &server, cx);
        assert!(!again, "from the folder: {from_folder}");
        fixture.save_password(second, "0ther", cx);
        let again = sends_it_again(&fixture, second, &server, cx);
        assert!(again, "nobody has refused this one");
        // Whoever saves the same one once more has not made it right.
        while fixture.tabs(cx) > 0 {
            fixture.close_tab(0, cx);
        }
        fixture.save_password(second, "s3cret", cx);
        assert!(!sends_it_again(&fixture, second, &server, cx));
    }
}

/// The server has said something about the password of before.
#[gpui_kit::test]
async fn a_password_saved_during_the_login_is_not_refused(cx: &mut TestAppContext) {
    let (fixture, id, server, _tab) = with_password(Some("s3cret"), cx).await;
    fixture.open_server(id, cx);
    forget_connection(&server);
    let verdict = fixture.tab_verdict(1, cx);
    fixture.save_password(id, "0ther", cx);
    verdict.refused();
    fixture.close_tab(1, cx);
    fixture.close_tab(0, cx);
    assert!(sends_it_again(&fixture, id, &server, cx));
}

/// Whatever the user is asked, only the session knows which password it has sent.
#[gpui_kit::test]
async fn only_the_saved_password_counts(cx: &mut TestAppContext) {
    let questions: [fn() -> LoginQuestion; 2] = [|| password(false), code];
    for question in questions {
        for saved in [false, true] {
            let (fixture, id, server, _tab) = with_password(Some("s3cret"), cx).await;
            fixture.open_server(id, cx);
            forget_connection(&server);
            fixture.update(cx, |main, _, _| {
                let login = main.tabs.iter().nth(1).unwrap().login.as_ref().unwrap();
                drop(login.prompt.ask(question()));
                login.prompt.refused(Refused::Password { saved });
            });
            fixture.close_tab(1, cx);
            fixture.close_tab(0, cx);
            assert_eq!(sends_it_again(&fixture, id, &server, cx), !saved);
        }
    }
}
