//! What a screen reader gets from the window.

use gpui_kit::VisualTestContext;

use super::*;

impl Fixture {
    /// The whole tree that goes to the system, with every property of each node. For what must
    /// not be there.
    pub fn accessibility_tree(&self, cx: &mut TestAppContext) -> String {
        VisualTestContext::from_window(self.window, cx).simulate_accessibility_activation();
        self.frame(cx);
        let tree = self.window(cx, |window, _| window.debug_a11y_tree_json());
        tree.expect("no tree")
    }

    /// The names and values in that tree, one on each line: what every screen reader finds.
    pub fn read_aloud(&self, cx: &mut TestAppContext) -> String {
        let tree = self.accessibility_tree(cx);
        let texts = tree.lines().filter_map(|line| {
            let line = line.trim();
            let text = ["\"label\": ", "\"value\": "];
            text.iter().find_map(|name| line.strip_prefix(name))
        });
        texts.collect::<Vec<_>>().join("\n")
    }

    fn reads(&self, expected: &[&str], cx: &mut TestAppContext) {
        let read = self.read_aloud(cx);
        for text in expected {
            assert!(read.contains(text), "{text}\n\n{read}");
        }
    }
}

#[gpui_kit::test]
async fn an_unknown_key_can_be_read(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let _answer = fixture.ask("SHA256:unknown", cx);
    let texts = [
        strings::UNKNOWN_KEY_TEXT,
        "web-01",
        "ssh-ed25519",
        "SHA256:unknown",
    ];
    fixture.reads(&texts, cx);
}

#[gpui_kit::test]
async fn a_changed_key_can_be_read(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    let changed = SshError::HostKeyChanged {
        old: "SHA256:old".into(),
        new: "SHA256:new".into(),
    };
    fixture.event(0, SessionEvent::Failed(changed), cx);
    let address = format!("127.0.0.1:{port}");
    let keys = [address.as_str(), "SHA256:old", "SHA256:new"];
    fixture.reads(&keys, cx);
    fixture.reads(
        &[strings::CHANGED_KEY_TEXT, strings::CHANGED_KEY_ADVICE],
        cx,
    );
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));

    fixture.choose_in_menu("web-01", strings::REPLACE_KEY_COMMAND, cx);
    assert!(fixture.has("key-replace", cx));
    fixture.reads(&keys, cx);
    fixture.reads(&[strings::REPLACE_KEY_TEXT], cx);
}

#[gpui_kit::test]
async fn the_question_before_closing_can_be_read(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    let _slow = jobs.next().unwrap();
    assert!(!fixture.close(cx));
    cx.executor()
        .advance_clock(super::super::closing::CLOSE_LIMIT);
    cx.run_until_parked();
    fixture.reads(&[strings::NOT_SAVED_YET], cx);
}

/// The warning, but not what is pasted: it can be a password.
#[gpui_kit::test]
async fn the_questions_before_a_paste_can_be_read(cx: &mut TestAppContext) {
    let (fixture, _, _server) = super::asking::connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    let paste = |text: String, cx: &mut TestAppContext| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        fixture.press("ctrl-shift-v", cx);
        assert!(fixture.has_dialog(cx));
        fixture.read_aloud(cx)
    };
    let read = paste("s3cret\n".into(), cx);
    assert!(read.contains(strings::PASTE_WARNING), "{read}");
    let tree = fixture.accessibility_tree(cx);
    assert!(!tree.contains("s3cret"), "{tree}");
    fixture.press("escape", cx);
    let read = paste("a".repeat(17 * 1024 * 1024), cx);
    assert!(read.contains(strings::PASTE_TOO_LARGE_ADVICE), "{read}");
}

/// Also two of them at once.
#[gpui_kit::test]
async fn a_short_message_can_be_read(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "web-01", cx);
    fixture.choose_in_menu("web-01", strings::REPLACE_KEY_COMMAND, cx);
    let host = strings::address(&HostId::new("web-01.example", 22));
    let first = strings::no_changed_key(&host);
    fixture.reads(&[&first], cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-host", "bad host", cx);
    assert!(!fixture.close(cx));
    assert_eq!(fixture.notices(cx), 2);
    fixture.reads(&[&first, strings::BAD_HOST], cx);
}
