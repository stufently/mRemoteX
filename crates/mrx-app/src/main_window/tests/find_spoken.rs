//! What a screen reader gets from the search in a terminal.

use super::find::{OPEN, showing};
use super::*;

impl Fixture {
    /// What a screen reader says of the end of the search.
    pub fn find_says(&self, cx: &mut TestAppContext) -> Option<String> {
        self.announced(cx).pop()
    }

    pub fn find_hint(&self, cx: &mut TestAppContext) -> Option<String> {
        self.has("find-hint", cx)
            .then(|| self.value_of("find-hint", cx))
    }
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

/// The system says only what is new: a changed text, or an element that was not there.
#[gpui_kit::test]
async fn the_same_end_is_said_again_after_each_search(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("one two", cx).await;
    for (text, says) in [
        ("x", strings::NO_MATCHES),
        ("two", strings::FOUND_FROM_THE_OTHER_END),
    ] {
        fixture.press(OPEN, cx);
        fixture.find(text, cx);
        fixture.press("enter", cx);
        let first = fixture.announced_elements(cx);
        assert_eq!(fixture.announced_elements(cx), first, "nobody has searched");
        fixture.press("enter", cx);
        let second = fixture.announced_elements(cx);
        assert_eq!((first.len(), second.len()), (1, 1));
        assert_ne!(first, second, "{text}");
        assert_eq!(fixture.announced(cx), [says]);
    }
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
