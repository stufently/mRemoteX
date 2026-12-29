//! Only the tab that somebody looks at may copy.

use gpui_kit::VisualTestContext;

use super::super::shell_fixture::shell;
use super::*;

#[gpui_kit::test]
async fn text_from_the_background_is_dropped(cx: &mut TestAppContext) {
    let leave_tab = |fixture: &Fixture, cx: &mut TestAppContext| fixture.click_tab(1, cx);
    let leave_window = |fixture: &Fixture, cx: &mut TestAppContext| {
        VisualTestContext::from_window(fixture.window, cx).deactivate_window();
    };
    let return_to_tab = |fixture: &Fixture, cx: &mut TestAppContext| fixture.click_tab(0, cx);
    let return_to_window = |fixture: &Fixture, cx: &mut TestAppContext| {
        fixture.window(cx, |window, _| window.activate_window());
    };
    type Act<'a> = &'a dyn Fn(&Fixture, &mut TestAppContext);
    let ways: [(&str, Act, Act); 2] = [
        ("another tab", &leave_tab, &return_to_tab),
        ("another window", &leave_window, &return_to_window),
    ];
    for (what, leave, come_back) in ways {
        for is_allowed in [true, false] {
            let row = format!("{what}, allowed: {is_allowed}");
            let Stand {
                fixture,
                clipboard,
                id,
                _server,
                ..
            } = stand(cx).await;
            fixture.connected(id, cx);
            fixture.click_tab(0, cx);
            if is_allowed {
                fixture.copies(0, "first", cx);
                fixture.choose(ALLOW, cx);
                assert_eq!(copied(&clipboard), ["first"], "{row}");
            }
            // It comes in time, but nobody has seen it yet.
            fixture.sends(0, &sequence("a moment before"), cx);
            leave(&fixture, cx);
            fixture.copies(0, "behind", cx);
            assert!(!fixture.wants_to_copy(cx), "{row}");
            // Before the next look at the terminal.
            fixture.sends(0, &sequence("still behind"), cx);
            come_back(&fixture, cx);
            fixture.look(cx);
            assert!(!fixture.wants_to_copy(cx), "{row}");
            assert!(copied(&clipboard).is_empty(), "{row}");
            // It works again.
            fixture.copies(0, "seen", cx);
            assert_eq!(fixture.wants_to_copy(cx), !is_allowed, "{row}");
            assert_eq!(copied(&clipboard).len(), usize::from(is_allowed), "{row}");
        }
    }
}

#[gpui_kit::test]
async fn a_local_shell_does_not_copy(cx: &mut TestAppContext) {
    let clipboard = free_clipboard(cx);
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    fixture.copies(0, "text", cx);
    assert!(!fixture.wants_to_copy(cx) && copied(&clipboard).is_empty());
}

/// Of all that comes in a short time only the last text gets to the clipboard.
#[gpui_kit::test]
async fn a_server_that_copies_all_the_time_is_slowed_down(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        _server,
        ..
    } = stand(cx).await;
    fixture.copies(0, "first", cx);
    fixture.choose(ALLOW, cx);
    fixture.copies(0, "second", cx);
    assert_eq!(copied(&clipboard), ["first", "second"]);
    for number in 0..100 {
        fixture.sends(0, &sequence(&number.to_string()), cx);
        fixture.next_frame(cx);
    }
    assert!(copied(&clipboard).is_empty());
    fixture.look(cx);
    assert_eq!(copied(&clipboard), ["99"]);

    // A text above the limit is told, once.
    let long = "x".repeat(800_000);
    for _ in 0..3 {
        fixture.copies(0, &long, cx);
    }
    assert!(copied(&clipboard).is_empty());
    assert_eq!(fixture.notices(cx), 1);
}
