//! A server shows its trusted key again after another one.

use super::*;

fn offers(fixture: &Fixture, cx: &TestAppContext) -> Vec<bool> {
    fixture.main.read_with(cx, |main, _| {
        let tabs = main.tabs.iter();
        tabs.map(|tab| tab.changed_key.is_some()).collect()
    })
}

#[gpui_kit::test]
async fn a_login_with_the_trusted_key_takes_the_offer_away(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let (_other, other_port) = silent_server();
    for port in [port, port, other_port, port] {
        fixture.quick("connect", port, cx);
    }
    let changed = || {
        SessionEvent::Failed(SshError::HostKeyChanged {
            old: "SHA256:old".into(),
            new: "SHA256:new".into(),
        })
    };
    for index in 0..3 {
        fixture.event(index, changed(), cx);
        fixture.click("key-refuse", cx);
    }
    // The question is open meanwhile, and so is one about another server.
    fixture.update(cx, |main, window, cx| {
        for index in [0, 2] {
            let id = main.tabs.iter().nth(index).unwrap().id;
            main.ask_to_replace(id, window, cx);
        }
    });
    let asked_about = |cx: &TestAppContext| {
        fixture.main.read_with(cx, |main, _| {
            let (id, notice) = main.notices.next(None).unwrap();
            assert_eq!(main.dialog.as_ref().unwrap().0, id);
            match notice {
                Notice::Replace { host, .. } => host.port(),
                notice => panic!("{notice:?}"),
            }
        })
    };
    assert_eq!(asked_about(cx), port);
    // Not a login yet, and then one.
    assert_eq!(offers(&fixture, cx), [true, true, true, false]);
    fixture.attach(3, cx);
    fixture.event(3, SessionEvent::Connected, cx);
    assert_eq!(offers(&fixture, cx), [false, false, true, false]);
    assert_eq!(asked_about(cx), other_port);
}
