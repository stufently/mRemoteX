//! Who answers an agent through this program sees at once that it goes on, perhaps.

use gpui_kit::test::TestInput;
use gpui_kit::{Bounds, ClipboardItem, ElementInputHandler, Focusable as _, MouseButton};

use super::super::agents::ASKS;
use super::going::{CODEX, OURS, alone, on_screen, two};
use super::listed::{PAUSE, listed};
use super::*;

const CLAUDE_ASKS: &str = "Claude: needs your answer (permission)";
const CODEX_ASKS: &str = "Codex: needs your answer (question)";
const CLAUDE_GOES_ON: &str = "Claude: maybe working";
const CODEX_GOES_ON: &str = "Codex: maybe working";

impl Fixture {
    /// The input method of the system, over the terminal on the screen.
    fn compose(&self, is_ready: bool, cx: &mut TestAppContext) {
        let view = self.main.read_with(cx, |main, _| {
            let tab = main.tabs.active_tab().unwrap();
            tab.view.clone()
        });
        self.window(cx, |window, cx| {
            let bounds = Bounds::new(Default::default(), size(px(800.), px(600.)));
            let mut input = TestInput::new(ElementInputHandler::new(bounds, view), window);
            input.compose_text(None, "に", None, cx);
            if is_ready {
                input.commit_text("日本", cx);
            }
        });
    }

    fn focus_terminal(&self, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| {
            let tab = main.tabs.active_tab().unwrap();
            tab.view.focus_handle(cx).focus(window, cx);
        });
        self.frame(cx);
    }
}

#[gpui_kit::test]
async fn all_input_of_a_person_is_an_answer(cx: &mut TestAppContext) {
    type Act = fn(&Fixture, &mut TestAppContext);
    let cases: [(&str, bool, Act); 8] = [
        ("key", true, |fixture, cx| fixture.press("down", cx)),
        ("text", true, |fixture, cx| {
            fixture.window(cx, |window, cx| window.input("y", cx));
        }),
        ("input method", true, |fixture, cx| {
            fixture.compose(true, cx)
        }),
        ("paste", true, |fixture, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string("yes".into()));
            fixture.press("ctrl-shift-v", cx);
        }),
        ("not ready", false, |fixture, cx| fixture.compose(false, cx)),
        ("our own key", false, |fixture, cx| {
            fixture.press("ctrl-shift-c", cx);
        }),
        ("reply of the terminal", false, |fixture, cx| {
            assert!(!fixture.writes(1, "\x1b[c", cx).is_empty());
        }),
        ("mouse", false, |fixture, cx| {
            fixture.writes(1, "\x1b[?1000h\x1b[?1006h", cx);
            let at = gpui_kit::point(px(900.), px(500.));
            fixture.click_at(at, MouseButton::Left, cx);
        }),
    ];
    for (what, is_answer, act) in cases {
        let (fixture, _, _server, [_, client]) = on_screen(&two(), cx).await;
        fixture.focus_terminal(cx);
        client.sent();
        assert_eq!(fixture.statuses(cx), [CLAUDE_ASKS, CODEX_ASKS]);
        act(&fixture, cx);
        let has_sent = !client.sent().is_empty();
        assert_eq!(has_sent, is_answer || what == "mouse", "{what}");
        let claude = [CLAUDE_ASKS, CLAUDE_GOES_ON][usize::from(is_answer)];
        assert_eq!(fixture.statuses(cx), [claude, CODEX_ASKS], "{what}");
    }
}

#[gpui_kit::test]
async fn the_answer_is_for_the_pane_on_the_screen(cx: &mut TestAppContext) {
    let second = Tmux {
        screens: vec![(OURS, 301)],
        ..two()
    };
    let (fixture, _, _server, _wires) = on_screen(&second, cx).await;
    fixture.press("y", cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert_eq!(fixture.statuses(cx), [CLAUDE_ASKS, CODEX_GOES_ON]);

    // Who goes to an agent answers at once, before the next poll.
    let (fixture, _, _server, [wire, _]) = on_screen(&two(), cx).await;
    fixture.double_click_row(CODEX, cx);
    wire.pane_is_shown(cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert_eq!(fixture.statuses(cx), [CLAUDE_ASKS, CODEX_GOES_ON]);

    // The next report of the agent says what it does.
    fixture.wait(PAUSE, cx);
    wire.find(&second.hook(302, "qwen", "done:none", 1), cx);
    assert_eq!(fixture.statuses(cx)[..2], [CLAUDE_ASKS, CODEX_GOES_ON]);
    // The keys of tmux have brought the first one back.
    fixture.wait(PAUSE, cx);
    wire.find(&two(), cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert_eq!(fixture.statuses(cx), [CLAUDE_GOES_ON, CODEX_GOES_ON]);

    // A new client has begun with the pane, and no poll knows it yet.
    let (fixture, _, _server, _wire) = listed(&alone(), cx).await;
    fixture.client(CODEX, OURS, &alone(), cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert_eq!(fixture.statuses(cx), [CLAUDE_ASKS, CODEX_GOES_ON]);
}

/// The same numbers of another user are another session.
#[gpui_kit::test]
async fn an_answer_does_not_go_to_another_login(cx: &mut TestAppContext) {
    let (fixture, id, _server, _wires) = on_screen(&two(), cx).await;
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    fixture.shell(id, cx).find(&two(), cx);
    fixture.show_tab(1, cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert_eq!(fixture.statuses(cx), [CLAUDE_ASKS, CODEX_ASKS]);
}

#[gpui_kit::test]
async fn an_answer_in_a_tab_without_tmux_counts(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let wire = fixture.shell(id, cx);
    wire.find(&Tmux::new(&[]), cx);
    fixture.writes(0, ASKS, cx);
    let row = |status: &str| {
        let agent = format!("web-01, Claude: {status}, tab");
        ["web-01".to_owned(), agent]
    };
    assert_eq!(fixture.rows(cx), row("needs your answer (question)"));
    fixture.window(cx, |window, cx| window.input("y", cx));
    // Such an agent says at once that it goes on. This one does not, so nobody knows.
    assert_eq!(fixture.rows(cx), row("needs your answer (question)"));
    let agents = fixture.agents(cx);
    assert!(agents.read_with(cx, |agents, _| agents.waiting().is_empty()));
    fixture.wait(Duration::from_secs(10), cx);
    assert_eq!(fixture.rows(cx), row("status unknown"));
}

/// tmux 3.9 says itself what the agent does, so nothing is guessed. But whoever wants to call a
/// person can see that one is there already.
#[gpui_kit::test]
async fn tmux_says_when_a_question_is_over(cx: &mut TestAppContext) {
    let tmux = Tmux {
        clients: vec![(OURS, 3)],
        ..Tmux::new(&[(3, "billing")])
    };
    let asks = |state| tmux.clone().hears(300, [state, "question", ""]);
    let (fixture, _, _server, [wire, _]) = on_screen(&asks("blocked"), cx).await;
    let agents = fixture.agents(cx);
    let answered = |cx: &TestAppContext| -> Vec<bool> {
        let waiting = agents.read_with(cx, |agents, _| agents.waiting());
        waiting.iter().map(|agent| agent.is_answered).collect()
    };
    assert_eq!(answered(cx), [false]);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert_eq!(answered(cx), [true]);
    for (state, expected) in [
        ("blocked", &[true][..]),
        ("working", &[]),
        // Another question.
        ("blocked", &[false]),
    ] {
        fixture.wait(PAUSE, cx);
        wire.find(&asks(state), cx);
        assert_eq!(answered(cx), expected, "{state}");
    }
}
