//! The search in a terminal.

use super::line::Line;
use super::shell_fixture::shell;
use super::*;
use crate::clipboard::tests::HeldClipboard;
use crate::terminal_view::TYPING_PAUSE;

pub const OPEN: &str = "ctrl-shift-f";

/// One tab with this on its screen.
pub async fn showing(output: &str, cx: &mut TestAppContext) -> (Fixture, Line) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    let line = fixture.replace_shell(cx);
    fixture.writes(0, output, cx);
    (fixture, line)
}

impl Fixture {
    /// Types into the field and waits until it is searched.
    pub fn find(&self, text: &str, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.input(text, cx));
        self.wait(TYPING_PAUSE, cx);
        self.frame(cx);
    }

    /// Its column and row on the screen, and the selected text.
    pub fn found(&self, cx: &TestAppContext) -> Option<((u16, usize), String)> {
        self.main.read_with(cx, |main, _| {
            let terminal = main.tabs.active_tab().unwrap().terminal();
            let model = terminal.model.lock();
            let lines = model.screen().lines.into_iter().enumerate();
            let mut runs =
                lines.flat_map(|(row, runs)| runs.into_iter().map(move |run| (row, run)));
            let (row, run) = runs.find(|(_, run)| run.style.selected)?;
            Some(((run.col, row), model.selected_text()?))
        })
    }

    pub fn match_at(&self, cx: &TestAppContext) -> Option<(u16, usize)> {
        self.found(cx).map(|(place, _)| place)
    }

    /// What a screen reader says of the end of the search.
    pub fn find_says(&self, cx: &mut TestAppContext) -> Option<String> {
        self.announced(cx).pop()
    }

    fn find_hint(&self, cx: &mut TestAppContext) -> Option<String> {
        self.has("find-hint", cx)
            .then(|| self.value_of("find-hint", cx))
    }
}

#[gpui_kit::test]
async fn the_keys_open_and_close_the_search(cx: &mut TestAppContext) {
    let (fixture, line) = showing("text", cx).await;
    // This one is of the program: a shell moves its cursor with it.
    fixture.press("ctrl-f", cx);
    assert_eq!(line.take(), "\x06");
    assert!(!fixture.has("find", cx));
    let by_menu = |cx: &mut TestAppContext| {
        fixture.click("tree-menu", cx);
        fixture.frame(cx);
        fixture.choose_item(strings::FIND_IN_TERMINAL, cx);
    };
    let by_key = |key: &'static str| {
        move |fixture: &Fixture, cx: &mut TestAppContext| fixture.press(key, cx)
    };
    let (latin, russian) = (by_key(OPEN), by_key("ctrl-shift-а"));
    let ways: [&dyn Fn(&mut TestAppContext); 3] = [
        &|cx| latin(&fixture, cx),
        &|cx| russian(&fixture, cx),
        &by_menu,
    ];
    for open in ways {
        open(cx);
        fixture.find("tex", cx);
        assert_eq!(fixture.value_of("find", cx), "tex");
        // Once more: the next letter begins another text.
        fixture.press(OPEN, cx);
        fixture.find("ex", cx);
        assert_eq!(fixture.value_of("find", cx), "ex");
        assert_eq!(line.take(), "");
        fixture.press("escape", cx);
        assert!(!fixture.has("find", cx));
        fixture.press("y", cx);
        assert_eq!(line.take(), "y", "the terminal has the keyboard");
    }
    fixture.press(OPEN, cx);
    fixture.click("find-close", cx);
    fixture.press("y", cx);
    assert!(!fixture.has("find", cx));
    assert_eq!(line.take(), "y");
}

#[gpui_kit::test]
async fn keys_and_buttons_go_from_match_to_match(cx: &mut TestAppContext) {
    let (fixture, line) = showing("ab 0\r\nab 1\r\nab 2\r\n", cx).await;
    fixture.press(OPEN, cx);
    fixture.window(cx, |window, cx| window.input("a", cx));
    assert_eq!(fixture.match_at(cx), None, "still typing");
    fixture.wait(TYPING_PAUSE, cx);
    assert_eq!(fixture.found(cx), Some(((0, 2), "a".into())));
    // A longer text can be at the same place.
    fixture.press("b", cx);
    fixture.wait(TYPING_PAUSE, cx);
    assert_eq!(fixture.found(cx), Some(((0, 2), "ab".into())));
    let other_end = Some(strings::FOUND_FROM_THE_OTHER_END);
    for (key, row, says) in [
        ("enter", 1, None),
        ("f3", 0, None),
        ("enter", 2, other_end),
        ("shift-enter", 0, other_end),
        ("shift-f3", 1, None),
    ] {
        fixture.press(key, cx);
        assert_eq!(fixture.match_at(cx), Some((0, row)), "{key}");
        assert_eq!(fixture.find_says(cx).as_deref(), says, "{key}");
    }
    for (button, row) in [("find-older", 0), ("find-newer", 1)] {
        fixture.click(button, cx);
        assert_eq!(fixture.match_at(cx), Some((0, row)), "{button}");
        fixture.press("enter", cx);
        fixture.press("shift-enter", cx);
        assert_eq!(
            fixture.match_at(cx),
            Some((0, row)),
            "the field has the keyboard"
        );
    }
    // Enter does not wait for the pause.
    fixture.press("x", cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.match_at(cx), None);
    let says = fixture.find_says(cx);
    assert_eq!(says.as_deref(), Some(strings::NO_MATCHES));
    assert_eq!(line.take(), "");
}

/// The keyboard is in the field, and nobody looks for a text beside it.
#[gpui_kit::test]
async fn a_screen_reader_says_how_the_search_has_ended(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("one two", cx).await;
    fixture.press(OPEN, cx);
    let nothing: [&str; 0] = [];
    for (text, says) in [("one", &nothing[..]), ("x", &[strings::NO_MATCHES])] {
        fixture.find(text, cx);
        assert_eq!(fixture.announced(cx), says, "{text}");
        // Once: the element has the text as its name and as its value.
        let read = fixture.read_aloud(cx);
        assert_eq!(read.matches(strings::NO_MATCHES).count(), 2 * says.len());
        fixture.press(OPEN, cx);
    }
    fixture.find("two", cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.announced(cx), [strings::FOUND_FROM_THE_OTHER_END]);
}

#[gpui_kit::test]
async fn a_match_is_not_copied(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("needle", cx).await;
    let clipboard = HeldClipboard::install(cx);
    clipboard.held.set(false);
    fixture.press(OPEN, cx);
    fixture.find("needle", cx);
    fixture.press("enter", cx);
    fixture.press("escape", cx);
    fixture.wait(Duration::from_secs(2), cx);
    assert!(clipboard.copied.borrow().is_empty());
}

#[gpui_kit::test]
async fn each_tab_has_its_own_search(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("one", cx).await;
    fixture.press(OPEN, cx);
    fixture.find("one", cx);
    fixture.click("new-shell", cx);
    fixture.choose_item("Command Prompt", cx);
    fixture.attach_shell(1, cx);
    assert!(!fixture.has("find", cx));
    fixture.press(OPEN, cx);
    fixture.find("two", cx);
    assert!(fixture.find_says(cx).is_some());
    fixture.press("ctrl-tab", cx);
    assert_eq!(fixture.value_of("find", cx), "one");
    assert_eq!(fixture.find_says(cx), None);
    // Its terminal has the keyboard, as after every change of the tab.
    fixture.press("ctrl-tab", cx);
    assert_eq!(fixture.value_of("find", cx), "two");
}

#[gpui_kit::test]
async fn a_program_with_a_screen_of_its_own_is_named(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("needle", cx).await;
    fixture.press(OPEN, cx);
    assert_eq!(fixture.find_hint(cx), None);
    fixture.writes(0, "\x1b[?1049h", cx);
    fixture.find("needle", cx);
    let says = [fixture.find_says(cx), fixture.find_hint(cx)];
    let expected = [strings::NO_MATCHES, strings::ONLY_THE_SCREEN];
    assert_eq!(says, expected.map(|text| Some(text.to_owned())));
}

/// The buttons show only icons.
#[gpui_kit::test]
async fn a_screen_reader_finds_the_names_of_the_search(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("text", cx).await;
    fixture.press(OPEN, cx);
    let heard = fixture.read_aloud(cx);
    for name in [
        strings::FIND_OLDER,
        strings::FIND_NEWER,
        strings::CLOSE_FIND,
    ] {
        assert!(heard.contains(name), "{name}\n\n{heard}");
    }
    let tree = fixture.accessibility_tree(cx);
    let field = format!("\"label\": \"{}\"", strings::FIND_IN_TERMINAL);
    assert!(tree.contains(&field), "{tree}");
}
