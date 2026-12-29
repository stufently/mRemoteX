//! The line over the terminal, whose texts can be of any length.

use gpui_kit::test::TestEventExt as _;
use gpui_kit::{Bounds, ElementId, Pixels, size};
use mrx_ssh::HostId;

use super::again::SECOND;
use super::*;

/// As Windows says it, in the language of the user.
const REASON: &str = "Попытка установить соединение была безуспешной, т.к. от другого компьютера за \
     требуемое время не получен нужный отклик, или было разорвано уже установленное соединение \
     из-за неверного отклика уже подключенного компьютера. (os error 10060)";

fn place_of(
    id: impl Into<ElementId>,
    fixture: &Fixture,
    cx: &mut TestAppContext,
) -> Bounds<Pixels> {
    let id = id.into();
    fixture.frame(cx);
    fixture.window(cx, |window, _| window.find(id).bounds())
}

/// What the terminal on the screen has over its last line, and how many rows there are.
fn picture(fixture: &Fixture, cx: &mut TestAppContext) -> (Vec<String>, usize) {
    fixture.frame(cx);
    fixture.frame(cx);
    fixture.main.read_with(cx, |main, _| {
        let tab = main.tabs.active_tab().unwrap();
        let mut lines = tab.lines();
        lines.pop();
        (lines, tab.measure().1.rows.into())
    })
}

#[gpui_kit::test]
async fn a_long_reason_leaves_the_terminal_alone(cx: &mut TestAppContext) {
    for width in [1122., 640.] {
        let (fixture, _, _server, _) = shown(cx).await;
        cx.simulate_window_resize(fixture.window, size(px(width), px(700.)));
        let (_, rows) = picture(&fixture, cx);
        let full: Vec<_> = (0..rows).map(|row| format!("row {row}")).collect();
        let full = format!("\x1b[?1049h\x1b[H{}", full.join("\r\n"));
        fixture.update(cx, |main, _, _| main.tabs.active_tab().unwrap().show(&full));
        let mut before = None;
        for (pause, reason) in [(1, "refused"), (2, REASON), (5, "one\ntwo"), (10, REASON)] {
            let refused = SshError::Network(reason.into());
            fixture.event(0, SessionEvent::Failed(refused), cx);
            assert!(fixture.says(0, cx).contains(reason));
            let button = place_of("connect-tab", &fixture, cx);
            assert!(button.right() <= px(width), "{button:?}");
            let now = (picture(&fixture, cx), button);
            assert_eq!((now.0.0[0].as_str(), now.0.1), ("row 0", rows));
            assert_eq!(*before.get_or_insert(now.clone()), now, "{width}, {reason}");
            fixture.wait(SECOND * pause, cx);
            assert_eq!(fixture.state(0, cx), "connecting");
            assert_eq!(picture(&fixture, cx), now.0, "{width}, {reason}");
        }
    }
}

/// The other texts of that line, in the smallest window.
#[gpui_kit::test]
async fn no_text_makes_the_line_higher(cx: &mut TestAppContext) {
    let (fixture, _, _server, _) = shown(cx).await;
    cx.simulate_window_resize(fixture.window, size(px(640.), px(400.)));
    let (_, rows) = picture(&fixture, cx);
    fixture.update(cx, |main, _, cx| {
        let tab = main.tabs.iter_mut().next().unwrap();
        tab.origin.host = Some(HostId::new(&"a-long-name.".repeat(20), 22));
        tab.tmux.as_mut().unwrap().incomplete = true;
        cx.notify();
    });
    assert!(fixture.texts(cx).contains(strings::SESSION_INCOMPLETE));
    assert_eq!(picture(&fixture, cx).1, rows);
    fixture.lose(0, cx);
    let button = place_of("connect-tab", &fixture, cx);
    assert!(button.right() <= px(640.), "{button:?}");
    assert_eq!(picture(&fixture, cx).1, rows);
}

#[gpui_kit::test]
async fn all_of_the_reason_is_under_the_pointer(cx: &mut TestAppContext) {
    let (fixture, _, _server, _) = shown(cx).await;
    cx.simulate_window_resize(fixture.window, size(px(1122.), px(700.)));
    for pause in [1, 2] {
        fixture.lose(0, cx);
        fixture.wait(SECOND * pause, cx);
    }
    let refused = SshError::Network(REASON.into());
    fixture.event(0, SessionEvent::Failed(refused), cx);
    let at = place_of("session-state", &fixture, cx).center();
    fixture.window(cx, |window, cx| window.pointer_move(at, None, cx));
    let value = |id: &'static str, cx: &mut TestAppContext| {
        fixture.frame(cx);
        fixture.window(cx, |window, _| window.find(id).value().map(String::from))
    };
    // The number of seconds is only where it goes on.
    for left in [4, 3] {
        fixture.wait(SECOND, cx);
        let hint = format!("Not connected: {REASON}.");
        let state = format!("Trying again in {left} s. {hint}");
        assert_eq!(value("session-state", cx), Some(state));
        assert_eq!(value("whole-text", cx), Some(hint));
    }
    let tip = place_of("whole-text", &fixture, cx);
    // In several lines, and inside the window.
    assert!(tip.left() >= px(0.) && tip.right() <= px(1122.), "{tip:?}");
    assert!(tip.size.height > px(60.), "{tip:?}");
}
