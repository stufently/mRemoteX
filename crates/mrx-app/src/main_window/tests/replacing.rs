//! "Replace server key…" in the menu of a tab.

use std::fs;

use gpui_kit::{Modifiers, MouseButton, VisualTestContext, point};
use mrx_ssh::{HostKeyStatus, fingerprint};
use russh::keys::PublicKey;

use super::*;
use crate::clipboard::tests::notices;

// Throwaway keys made by ssh-keygen for the tests.
const OLD: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";
const NEW: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX";
const THIRD: &str = "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBOm09rb3nKgWJloNPRKpA8/qgl8DNSk9HxtMJnxACWS8OPATFrXJAiyRBAEE38Oq27AF5+5hsXebncy2T51lTgs=";

fn key(openssh: &str) -> PublicKey {
    PublicKey::from_openssh(openssh).unwrap()
}

struct Replacing {
    fixture: Fixture,
    host: HostId,
    keys: Arc<HostKeyStore>,
    _server: TcpListener,
}

impl Replacing {
    /// A tab for a server whose key is `OLD`.
    async fn new(cx: &mut TestAppContext) -> Self {
        let (server, port) = silent_server();
        let known = format!(
            r#"{{"version":1,"hosts":[{{"host":"127.0.0.1","port":{port},"key":"{OLD}"}}]}}"#
        );
        let fixture = Fixture::with_store(Some(&known), cx).await;
        let keys = fixture.keys(cx);
        fixture.quick("connect", port, cx);
        fixture.frame(cx);
        Self {
            fixture,
            host: HostId::new("127.0.0.1", port),
            keys,
            _server: server,
        }
    }

    /// As a session does it when the server shows `NEW`. The message is closed again.
    fn refuse_the_new_key(&self, cx: &mut TestAppContext) {
        let old = fingerprint(&key(OLD));
        let refused = HostKeyStatus::Changed {
            old_fingerprint: old.clone(),
        };
        assert_eq!(self.keys.check(&self.host, &key(NEW)), refused);
        let new = fingerprint(&key(NEW));
        self.fixture.update(cx, |main, window, cx| {
            let id = main.tabs.iter().next().unwrap().id;
            let error = SshError::HostKeyChanged { old, new };
            main.on_session_event(id, Some(SessionEvent::Failed(error)), window, cx);
        });
        self.fixture.click("key-refuse", cx);
        assert!(!self.fixture.has_dialog(cx));
    }

    fn choose_the_command(&self, cx: &mut TestAppContext) {
        self.fixture.frame(cx);
        let tab = self.fixture.main.read_with(cx, |main, _| {
            main.tab_scroll.bounds_for_item(0).unwrap().center()
        });
        let mut visual = VisualTestContext::from_window(self.fixture.window, cx);
        visual.simulate_mouse_down(tab, MouseButton::Right, Modifiers::none());
        visual.simulate_mouse_up(tab, MouseButton::Right, Modifiers::none());
        self.fixture.frame(cx);
        let menu = self
            .fixture
            .window(cx, |window, _| window.try_find("popup-menu").is_some());
        assert!(menu, "the tab has a menu");
        let mut visual = VisualTestContext::from_window(self.fixture.window, cx);
        visual.simulate_click(tab + point(px(30.), px(17.)), Modifiers::none());
        self.fixture.frame(cx);
    }

    fn agree(&self, cx: &mut TestAppContext) {
        crate::double_click::let_time_pass();
        self.fixture.click("key-replace", cx);
        assert!(!self.fixture.has_dialog(cx));
    }

    fn is_trusted(&self, openssh: &str) -> bool {
        self.keys.check(&self.host, &key(openssh)) == HostKeyStatus::Trusted
    }

    fn file(&self) -> String {
        fs::read_to_string(self.fixture.dir.path().join("known_hosts.json")).unwrap()
    }
}

#[gpui_kit::test]
async fn the_key_is_replaced_only_after_a_clear_yes(cx: &mut TestAppContext) {
    let test = Replacing::new(cx).await;
    test.choose_the_command(cx);
    assert!(!test.fixture.has_dialog(cx), "the key has not changed");

    test.refuse_the_new_key(cx);
    let before = test.file();
    for key in ["enter", "space", "escape"] {
        test.choose_the_command(cx);
        assert!(test.fixture.has_dialog(cx), "{key}");
        test.fixture.main.read_with(cx, |main, _| {
            let expected = Notice::Replace {
                host: test.host.clone(),
                old: fingerprint(&self::key(OLD)),
                new: fingerprint(&self::key(NEW)),
            };
            assert_eq!(*main.notices.next(None).unwrap().1, expected);
        });
        // The second click of a double click.
        test.fixture.click("key-replace", cx);
        assert!(test.fixture.has_dialog(cx), "{key}");
        crate::double_click::let_time_pass();
        test.fixture.press(key, cx);
        assert!(!test.fixture.has_dialog(cx), "{key}");
    }
    assert!(test.is_trusted(OLD) && !test.is_trusted(NEW));
    assert_eq!(test.file(), before);

    test.choose_the_command(cx);
    test.agree(cx);
    // Not `wait_until`: the session of this tab reports its own end after a while.
    let start = Instant::now();
    while notices(test.fixture.window, cx) == 0 {
        assert!(start.elapsed() < Duration::from_secs(10), "no answer");
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
    let changed =
        |main: &MainWindow, _: &App| main.tabs.iter().any(|tab| tab.changed_key.is_some());
    assert!(!test.fixture.main.read_with(cx, changed));
    assert!(test.is_trusted(NEW) && !test.is_trusted(OLD));
    assert!(test.file().contains(NEW) && !test.file().contains(OLD));
    assert_eq!(notices(test.fixture.window, cx), 1);
    // It connects only when the user wants it.
    let tabs = test.fixture.main.read_with(cx, |main, _| main.tabs.len());
    assert_eq!(tabs, 1);
    assert_eq!(test.fixture.reasons(cx).len(), 1);
    test.choose_the_command(cx);
    assert!(!test.fixture.has_dialog(cx), "it is done");
}

#[gpui_kit::test]
async fn a_replacement_that_fails_is_explained(cx: &mut TestAppContext) {
    let test = Replacing::new(cx).await;
    test.refuse_the_new_key(cx);
    let problem = |cx: &mut TestAppContext| {
        test.fixture.wait_until(cx, |main| main.problem.is_some());
        let problem = |main: &mut MainWindow, _: &mut Window, _: &mut Context<MainWindow>| {
            main.problem.take().unwrap().to_string()
        };
        test.fixture.update(cx, problem)
    };

    // While the question is open, the server shows a third key.
    test.choose_the_command(cx);
    test.keys.check(&test.host, &key(THIRD));
    test.agree(cx);
    let text = problem(cx);
    assert!(text.contains(&strings::address(&test.host)), "{text}");
    assert!(text.contains("Connect again"), "{text}");

    test.keys.check(&test.host, &key(NEW));
    let theirs = r#"{"version":1,"hosts":[]}"#;
    fs::write(test.fixture.dir.path().join("known_hosts.json"), theirs).unwrap();
    test.choose_the_command(cx);
    test.agree(cx);
    let text = problem(cx);
    assert!(text.contains("start this program again"), "{text}");
    assert_eq!(test.file(), theirs);
    assert!(test.is_trusted(OLD) && !test.is_trusted(NEW));
    assert_eq!(notices(test.fixture.window, cx), 0);
}
