//! Two servers whose sessions have the same name and even the same numbers.

use mrx_core::SavedTab;

use super::ending::said;
use super::listed::PAUSE;
use super::*;

#[gpui_kit::test]
async fn each_server_has_its_own_sessions(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let tmux = Tmux::new(&[(3, "billing")]);
    let [(_, first, _server), second] = ["web-01", "web-02"].map(|name| {
        let (server, port) = silent_server();
        let id = fixture.here(None, name, port, cx);
        let wire = fixture.shell(id, cx);
        wire.find(&tmux, cx);
        (id, wire, server)
    });
    let both = ["web-01", "billing", "web-02", "billing"];
    assert_eq!(fixture.rows(cx), both);

    // With the search only the second one is there.
    fixture.type_into("tree-search", "web-02", cx);
    assert_eq!(fixture.rows(cx), both[2..]);
    fixture.client("billing", 4711, &tmux, cx);
    let (tabs, active) = fixture.saved_tabs(cx);
    assert_eq!(active, Some(2));
    let SavedTab::Tmux { server, session } = &tabs[2] else {
        panic!("no session");
    };
    let port = second.2.local_addr().unwrap().port();
    assert_eq!((*server, session.port), (second.0, port));

    fixture.choose_in_menu("billing, open", strings::END_SESSION, cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("on the server \"web-02\""), "{texts}");
    fixture.choose("end-agree", cx);
    assert_eq!((first.polls(), second.1.polls()), (0, 1));
    second.1.find(&tmux, cx);
    assert_eq!((first.polls(), second.1.polls()), (0, 1));
    let script = second.1.polls.borrow()[0].script.clone();
    assert!(script.contains("kill-session -t $3'"), "{script}");
    second.1.say(&said("~R0\n", ""), cx);

    fixture.click("tree-search", cx);
    fixture.press("escape", cx);
    fixture.wait(PAUSE, cx);
    first.find(&tmux, cx);
    second.1.find(&Tmux::new(&[]), cx);
    assert_eq!(fixture.rows(cx), both[..3], "neither open nor gone");
}
