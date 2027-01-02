//! Pictures that are pasted into a terminal.

use std::cell::RefCell;

use gpui_kit::{ClipboardEntry, ClipboardItem, Image, ImageFormat};
use mrx_core::SavedTab;
use mrx_ssh::{ExecLimits, PtySize};

use super::going::{OURS, on_screen, two};
use super::listed::listed;
use super::*;
use crate::terminal_view::Remote;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and a zero: \0";

type Asked = (Vec<u8>, oneshot::Sender<Answer>);

/// A connection that keeps the scripts for a picture until the test answers them.
#[derive(Clone, Default)]
struct Camera {
    wire: Wire,
    asked: Rc<RefCell<Vec<Asked>>>,
}

impl Remote for Camera {
    fn send(&self, bytes: Vec<u8>) {
        self.wire.send(bytes);
    }

    fn resize(&self, _: PtySize) {}

    fn close(&self) {}

    fn exec(&self, _: &'static str, stdin: Vec<u8>, _: ExecLimits) -> oneshot::Receiver<Answer> {
        let (answer, receiver) = oneshot::channel();
        self.asked.borrow_mut().push((stdin, answer));
        receiver
    }
}

impl Camera {
    fn take(&self, index: usize, fixture: &Fixture, cx: &mut TestAppContext) -> Self {
        let camera = Self::default();
        fixture.update(cx, |main, _, cx| {
            let tab = main.tabs.iter_mut().nth(index).unwrap();
            tab.attach(Some(Rc::new(camera.clone())), cx);
            tab.view.update(cx, |view, _| view.take_input());
        });
        camera
    }

    /// What the only script gets, and its answer.
    fn answer(&self, say: impl Fn(&str) -> String, cx: &mut TestAppContext) -> Vec<u8> {
        let (stdin, answer) = self.asked.borrow_mut().pop().expect("nothing was asked");
        assert!(self.asked.borrow().is_empty());
        let mark = mark_in(&String::from_utf8_lossy(&stdin));
        let output = ExecOutput {
            stdout: format!("{mark}BEGIN\n{}{mark}END\n", say(&mark)).into(),
            ..ExecOutput::default()
        };
        let _ = answer.send(Ok(output));
        cx.run_until_parked();
        stdin
    }

    fn shows(&self, pane: u32, program: &str, cx: &mut TestAppContext) {
        let front =
            |n: &str| format!("{n}C{OURS}:812:1798300000:$3:@{pane}:%{pane}:0:0:{program}\n");
        let asked = self.answer(front, cx);
        assert!(!asked.ends_with(PNG), "a question and no picture");
    }

    fn saves(&self, cx: &mut TestAppContext) {
        let path = |n: &str| format!("{n}SAVED/home/it is/paste-1-{}.png\n", &n[3..]);
        let sent = self.answer(path, cx);
        assert!(sent.ends_with(PNG), "other bytes");
    }
}

fn copy_picture(text: Option<&str>, cx: &TestAppContext) {
    let image = Image::from_bytes(ImageFormat::Png, PNG.to_vec());
    let text = text.map(|text| ClipboardEntry::from(text.to_owned()));
    cx.write_to_clipboard(ClipboardItem {
        entries: [ClipboardEntry::Image(image)]
            .into_iter()
            .chain(text)
            .collect(),
    });
}

/// What breaks: the path is typed into another pane, session or connection than the picture was
/// pasted into, or is lost; or a second picture takes the place of the first one.
#[gpui_kit::test]
async fn a_path_goes_only_where_the_picture_was_pasted(cx: &mut TestAppContext) {
    for case in [
        "same",
        "typed",
        "pane",
        "program",
        "session",
        "connection",
        "early key",
        "late key",
    ] {
        let (fixture, _, _server, _) = on_screen(&two(), cx).await;
        let camera = Camera::default().take(1, &fixture, cx);
        fixture.show_tab(1, cx);
        fixture.update(cx, |main, _, _| {
            main.tabs.iter().nth(1).unwrap().show("\x1b[?2004h");
        });
        copy_picture(None, cx);
        fixture.frame(cx);
        let grid = fixture.grid(cx);
        fixture.press("ctrl-v", cx);
        fixture.press("ctrl-shift-v", cx);
        assert_eq!(camera.wire.sent(), "", "{case}: no key and no path yet");
        assert!(
            fixture
                .read_aloud(cx)
                .contains(strings::STILL_SENDING_PICTURE)
        );
        if case == "early key" {
            fixture.press("ctrl-b", cx);
            camera.wire.sent();
        }
        camera.shows(300, "node: a", cx);
        assert!(fixture.read_aloud(cx).contains(strings::SENDING_PICTURE));
        assert_eq!(fixture.grid(cx), grid, "the terminal has another size");
        if case == "typed" {
            fixture.press("ctrl-a", cx);
            camera.wire.sent();
        }
        camera.saves(cx);
        match case {
            "session" => fixture.update(cx, |main, _, _| {
                let tab = main.tabs.iter_mut().nth(1).unwrap();
                if let SavedTab::Tmux { session, .. } = &mut tab.origin.saved {
                    session.id = 4;
                }
            }),
            "connection" => fixture.update(cx, |main, _, _| {
                main.tabs.iter_mut().nth(1).unwrap().attempt += 1;
            }),
            // The pane could change after the answer: it is asked once more.
            "late key" => {
                fixture.press("ctrl-b", cx);
                camera.wire.sent();
                camera.shows(300, "node: a", cx);
            }
            _ => {}
        }
        let pane = if matches!(case, "pane" | "late key") {
            301
        } else {
            300
        };
        let program = match case {
            "program" => "node: b",
            _ => "node: a",
        };
        if case != "early key" {
            camera.shows(pane, program, cx);
        }
        let (shown, sent) = (fixture.read_aloud(cx), camera.wire.sent());
        let typed =
            sent.starts_with("\x1b[200~'/home/it is/paste-1-") && sent.ends_with(".png'\x1b[201~");
        if matches!(case, "same" | "typed") {
            assert!(typed, "{case}: {sent:?}");
            assert!(!shown.contains("/home/it is/"), "{case}");
            continue;
        }
        assert_eq!(sent, "", "{case}");
        assert!(
            shown.contains("something else now: '/home/it is/"),
            "{case}"
        );
        // A person can still have it, where the tab is now.
        fixture.click("insert-picture", cx);
        assert!(camera.wire.sent().contains("/home/it is/"), "{case}");
    }
}

/// What breaks: a picture is sent although there is text, or although Ctrl+V is for an editor, and the
/// program does not get what it did get before.
#[gpui_kit::test]
async fn text_and_other_programs_come_before_the_picture(cx: &mut TestAppContext) {
    let (fixture, _, _server, _) = listed(&Tmux::new(&[]), cx).await;
    let camera = Camera::default().take(0, &fixture, cx);
    let cases = [
        // A line to type into, an editor, and a program that knows no paste.
        (
            "\x1b[?2004h",
            Some("text"),
            "ctrl-shift-v",
            "\x1b[200~text\x1b[201~",
        ),
        ("", Some("text"), "ctrl-v", "\x16"),
        ("\x1b[?1h", None, "ctrl-v", "\x16"),
        ("\x1b[?1;2004l", None, "ctrl-v", "\x16"),
    ];
    for (output, text, key, expected) in cases {
        fixture.update(cx, |main, _, _| {
            main.tabs.iter().next().unwrap().show(output);
        });
        copy_picture(text, cx);
        fixture.press(key, cx);
        assert_eq!(camera.wire.sent(), expected, "{output:?} {key}");
        assert!(camera.asked.borrow().is_empty(), "{output:?} {key}");
    }
    // The other ways to paste mean the picture in every program.
    let full = strings::PICTURE_DISK_FULL;
    let answers = [
        ("shift-insert", "FULL\n", full),
        ("ctrl-shift-v", "FULL\n", full),
        // A path of another file, and one that is more than a path.
        (
            "ctrl-shift-v",
            "SAVED/home/other.png\n",
            strings::PICTURE_NOT_SAVED,
        ),
        (
            "ctrl-shift-v",
            "SAVED/home/\nrun/paste-1-RANDOM.png\n",
            strings::PICTURE_NOT_SAVED,
        ),
    ];
    for (key, said, expected) in answers {
        fixture.press(key, cx);
        camera.answer(|n| format!("{n}{}", said.replace("RANDOM", &n[3..])), cx);
        assert!(fixture.read_aloud(cx).contains(expected), "{said:?}");
        fixture.click("forget-picture", cx);
    }
    assert_eq!(camera.wire.sent(), "");

    // A program that looks like an agent, in a tab without tmux. After Enter another one can be there.
    fixture.update(cx, |main, _, _| {
        main.tabs.iter().next().unwrap().show("\x1b[?1l\x1b[?2004h");
    });
    for is_left in [false, true] {
        fixture.press("ctrl-v", cx);
        if is_left {
            fixture.press("enter", cx);
            assert_eq!(camera.wire.sent(), "\r");
        }
        camera.saves(cx);
        let sent = camera.wire.sent();
        let is_typed = sent.starts_with("\x1b[200~'/home/it is/") && sent.ends_with("'\x1b[201~");
        assert_eq!((is_typed, sent.is_empty()), (!is_left, is_left), "{sent:?}");
        assert_eq!(fixture.has("insert-picture", cx), is_left);
    }
}
