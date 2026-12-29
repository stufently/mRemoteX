//! Questions and messages about host keys.

use super::*;

#[gpui_kit::test]
async fn the_default_answer_to_an_unknown_key_is_no(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for key in ["enter", "space", "escape"] {
        let mut answers = [(); 10].map(|()| fixture.ask("SHA256:A", cx));
        assert!(fixture.has_dialog(cx), "{key}");
        fixture.press(key, cx);
        assert!(answers.iter_mut().all(no_answer), "{key}: too fast");
        crate::double_click::let_time_pass();
        fixture.press(key, cx);
        for answer in &mut answers {
            assert_eq!(answer.try_recv(), Ok(false), "{key}");
        }
        assert!(
            !fixture.has_dialog(cx),
            "{key}: one dialog for ten sessions"
        );
    }
}

#[gpui_kit::test]
async fn trust_counts_for_the_key_on_the_screen(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let mut first = fixture.ask("SHA256:A", cx);
    let mut second = fixture.ask("SHA256:B", cx);
    fixture.click("key-trust", cx);
    assert!(no_answer(&mut first), "too fast to have been read");
    crate::double_click::let_time_pass();
    fixture.click("key-trust", cx);
    assert_eq!(first.try_recv(), Ok(true));
    assert!(fixture.has_dialog(cx));

    // The second click of a double click.
    fixture.click("key-trust", cx);
    assert!(no_answer(&mut second));
    fixture.click("key-refuse", cx);
    assert_eq!(second.try_recv(), Ok(false));
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_question_that_nobody_waits_for_disappears(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let answer = fixture.ask("SHA256:A", cx);
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(fixture.has_dialog(cx));
    drop(answer);
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_changed_key_can_only_be_refused(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.update(cx, |main, window, cx| {
        let host = HostId::new("web-01", 22);
        main.notices
            .changed(host, "SHA256:A".into(), "SHA256:B".into(), None);
        main.show_questions(window, cx);
    });
    fixture.frame(cx);
    let trust = fixture.window(cx, |window, _| window.try_find("key-trust").is_some());
    assert!(!trust);
    fixture.click("key-refuse", cx);
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_session_with_a_changed_key_opens_the_dialog(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.quick("connect", port, cx);
    let fail = |error, cx: &mut TestAppContext| {
        fixture.update(cx, |main, window, cx| {
            let id = main.tabs.active_tab().unwrap().id;
            main.on_session_event(id, Some(SessionEvent::Failed(error)), window, cx);
        });
        fixture.frame(cx);
    };
    fail(SshError::HostKeyRejected, cx);
    assert!(!fixture.has_dialog(cx), "another failure is no question");
    fixture.quick("connect", port, cx);

    let (old, new) = ("SHA256:old".to_owned(), "SHA256:new".to_owned());
    fail(SshError::HostKeyChanged { old, new }, cx);
    assert!(fixture.has_dialog(cx));
    fixture.main.read_with(cx, |main, _| {
        let expected = Notice::Changed {
            host: HostId::new("127.0.0.1", port),
            old: "SHA256:old".into(),
            new: "SHA256:new".into(),
        };
        let (id, notice) = main.notices.next(None).unwrap();
        assert_eq!(*notice, expected);
        assert_eq!(main.dialog.as_ref().unwrap().0, id);
    });
    let trust = fixture.window(cx, |window, _| window.try_find("key-trust").is_some());
    assert!(!trust);
    let reasons = fixture.reasons(cx);
    assert!(
        reasons[1].contains("the host key has changed"),
        "{reasons:?}"
    );
    fixture.click("key-refuse", cx);
    assert!(!fixture.has_dialog(cx));
}
