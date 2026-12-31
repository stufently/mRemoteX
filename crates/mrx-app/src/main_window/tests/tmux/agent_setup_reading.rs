//! The changes can be read before the consent: with the eyes, with the keyboard alone and with a
//! screen reader.

use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::{Bounds, Pixels};
use mrx_core::Agent;

use super::agent_host::*;
use super::*;

impl Fixture {
    fn line(&self, index: usize, cx: &mut TestAppContext) -> Option<Bounds<Pixels>> {
        self.frame(cx);
        self.window(cx, |window, _| {
            window.try_find(("line", index)).map(|line| line.bounds())
        })
    }

    pub fn bounds_of(&self, id: &'static str, cx: &mut TestAppContext) -> Bounds<Pixels> {
        self.frame(cx);
        self.window(cx, |window, _| window.find(id).bounds())
    }
}

#[gpui_kit::test]
async fn a_screen_reader_finds_the_added_lines(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude]);
    let (fixture, _, _server, _) = setting_up(&host, cx).await;
    let read = fixture.read_aloud(cx);
    for text in [
        strings::SETUP_CHANGES,
        "settings.json",
        "Added line 1: ",
        "Added line 3: { \\\"matcher\\\"",
    ] {
        assert!(read.contains(text), "{text}\n\n{read}");
    }
    fixture.click("setup-changes", cx);
    fixture.press("end", cx);
    let read = fixture.read_aloud(cx);
    assert!(read.contains("Script line "), "{read}");
}

/// Nothing is to the right of the box, so there is nothing to miss.
#[gpui_kit::test]
async fn a_long_line_goes_on_below(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude]);
    let (fixture, _, _server, _) = setting_up(&host, cx).await;
    let list = fixture.bounds_of("setup-changes", cx);
    // The first command, after the path, two notes and two lines.
    let (short, long) = (fixture.line(3, cx).unwrap(), fixture.line(5, cx).unwrap());
    assert!(long.size.height >= short.size.height * 2., "{long:?}");
    assert!(long.right() <= list.right(), "{long:?} in {list:?}");
}

/// In a window that is too low for all of it.
#[gpui_kit::test]
async fn the_keyboard_reaches_everything(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude, Agent::Codex, Agent::Qwen]);
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    cx.simulate_window_resize(fixture.window, size(px(1480.), px(600.)));
    let button = fixture.bounds_of("setup-write", cx);
    assert!(button.bottom() < px(600.), "{button:?}");
    let before = fixture.bounds_of("setup-text", cx).top();
    // Wherever the keyboard is, also on a button.
    for tabs in 0..3 {
        fixture.press("pagedown", cx);
        assert!(
            fixture.bounds_of("setup-text", cx).top() < before,
            "{tabs} tabs"
        );
        for _ in 0..4 {
            fixture.press("pageup", cx);
        }
        assert_eq!(
            fixture.bounds_of("setup-text", cx).top(),
            before,
            "{tabs} tabs"
        );
        fixture.press("tab", cx);
    }
    let list = fixture.bounds_of("setup-changes", cx);
    assert!(list.bottom() < button.top(), "{list:?}");
    fixture.click("setup-changes", cx);
    let first = fixture.line(3, cx).unwrap().top();
    fixture.press("down", cx);
    assert!(fixture.line(3, cx).unwrap().top() < first);
    fixture.press("pagedown", cx);
    assert_eq!(
        fixture.bounds_of("setup-changes", cx),
        list,
        "only the list moves"
    );
    assert_eq!(wire.polls(), 0);
}

/// In the smallest window, before anybody has scrolled.
#[gpui_kit::test]
async fn the_changes_are_next_to_the_button(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude, Agent::Codex, Agent::Qwen]);
    for problem in [false, true] {
        let (fixture, _, _server, wire) = setting_up(&host, cx).await;
        if problem {
            fixture.choose("setup-write", cx);
            wire.say(&|_| Err(ExecError::Lost), cx);
            host.found(&wire, cx);
        }
        cx.simulate_window_resize(fixture.window, crate::settings::place::MIN_SIZE);
        let button = fixture.bounds_of("setup-write", cx);
        assert!(button.bottom() < px(400.), "{button:?}");
        let list = fixture.bounds_of("setup-changes", cx);
        assert!(list.bottom() <= button.top(), "{list:?} over {button:?}");
        let line = fixture.line(0, cx).unwrap();
        assert!(list.size.height > line.size.height * 3., "{list:?}");
        // The bars take their place from nobody.
        let agents = fixture.bounds_of("setup-content", cx);
        assert!(agents.bottom() <= list.top(), "{agents:?} over {list:?}");
        let text = fixture.bounds_of("setup-text", cx);
        assert!(agents.size.height > text.size.height, "{agents:?}");
        for (text, around) in [(text, agents), (line, list)] {
            let room = around.right() - text.right();
            assert!(room >= Scrollbar::width(), "{text:?} in {around:?}");
        }
    }
}
