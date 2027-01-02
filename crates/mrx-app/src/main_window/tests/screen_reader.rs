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

    /// What it says by itself as soon as it appears. Only a `LiveRegion` of the kit has this role.
    pub fn announced(&self, cx: &mut TestAppContext) -> Vec<String> {
        let tree = self.accessibility_tree(cx);
        let nodes = tree.split("\"aria\": {").skip(1);
        let nodes = nodes.filter(|node| node.contains("\"role\": \"Status\""));
        let texts = nodes.filter_map(|node| {
            let (_, text) = node.split_once("\"label\": \"")?;
            Some(text.split_once('"')?.0.to_owned())
        });
        texts.collect()
    }

    /// Who the system thinks they are. One with another number is new to it.
    pub fn announced_elements(&self, cx: &mut TestAppContext) -> Vec<String> {
        let tree = self.accessibility_tree(cx);
        let nodes = tree.split("\"accesskit_id\": \"").skip(1);
        let nodes = nodes.filter(|node| node.contains("\"role\": \"Status\""));
        nodes
            .filter_map(|node| Some(node.split_once('"')?.0.to_owned()))
            .collect()
    }

    /// What a dialog explains: a screen reader says it when the dialog opens, and finds it once
    /// more as an element inside.
    fn explains(&self, text: &str, cx: &mut TestAppContext) {
        let tree = self.accessibility_tree(cx);
        // The properties of each node, of which the role is one.
        let mut nodes = tree.split("\"aria\": {").skip(1);
        let description = format!("\"description\": \"{text}\"");
        let is_dialog = |node: &str| node.contains("\"role\": \"AlertDialog\"");
        let is_said = nodes.any(|node| node.contains(&description) && is_dialog(node));
        assert!(is_said, "{text}\n\n{tree}");
        let value = format!("\"value\": \"{text}\"");
        assert_eq!(tree.matches(&value).count(), 1, "{text}\n\n{tree}");
        // It is where the text is. The title has one line, and the text another one at least.
        let place = self.window(cx, |window, _| window.find("description").bounds());
        assert!(
            place.size.height > px(35.) && place.size.width > px(300.),
            "{place:?}"
        );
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
    fixture.reads(&["web-01", "ssh-ed25519", "SHA256:unknown"], cx);
    fixture.explains(strings::UNKNOWN_KEY_TEXT, cx);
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
    fixture.reads(&[strings::CHANGED_KEY_ADVICE], cx);
    fixture.explains(strings::CHANGED_KEY_TEXT, cx);
    crate::double_click::let_time_pass();
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));

    fixture.choose_in_menu("web-01", strings::REPLACE_KEY_COMMAND, cx);
    assert!(fixture.has("key-replace", cx));
    fixture.reads(&keys, cx);
    fixture.explains(strings::REPLACE_KEY_TEXT, cx);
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
    fixture.explains(strings::NOT_SAVED_YET, cx);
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
    };
    paste("s3cret\n".into(), cx);
    fixture.explains(strings::PASTE_WARNING, cx);
    let tree = fixture.accessibility_tree(cx);
    assert!(!tree.contains("s3cret"), "{tree}");
    fixture.press("escape", cx);
    paste("a".repeat(17 * 1024 * 1024), cx);
    fixture.explains(strings::PASTE_TOO_LARGE_ADVICE, cx);
}

/// The kit names a button by its text or its tooltip.
#[gpui_kit::test]
async fn every_button_has_a_name(cx: &mut TestAppContext) {
    let (fixture, id, _server) = super::asking::connecting(cx).await;
    let tree = fixture.accessibility_tree(cx);
    // The properties of each node.
    let nodes = tree.split("\"aria\": {").skip(1);
    let nodes = nodes.map(|node| node.split('}').next().unwrap());
    let mut buttons = nodes.filter(|node| node.contains("\"role\": \"Button\""));
    let nameless = buttons.find(|button| !button.contains("\"label\": \""));
    assert_eq!(nameless, None);
    fixture.reads(
        &[strings::ALL_TABS, strings::NEW_SHELL, strings::CLOSE_TAB],
        cx,
    );

    // The arrow does what the one of the kit did.
    let _line = fixture.open_server(id, cx);
    assert_eq!(fixture.active(cx), Some(1));
    fixture.click("all-tabs", cx);
    let titles = fixture.titles(cx).into_iter();
    let lines: Vec<_> = titles
        .map(|title| format!("{title}, Connecting…"))
        .collect();
    assert_eq!(fixture.menu(cx), lines);
    fixture.choose_item(&lines[0], cx);
    assert_eq!(fixture.active(cx), Some(0));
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
