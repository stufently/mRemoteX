//! What of the agents can be seen without scrolling, and that there are more of them.

use gpui_kit::component::Theme;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::{Bounds, Pixels, ScrollDelta, ScrollEvent, Size, VisualTestContext, point};
use mrx_core::{Agent, Command};

use super::agent_host::*;
use super::*;
use crate::settings::place::MIN_SIZE;

const ALL: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];

impl Fixture {
    fn resize(&self, size: Size<Pixels>, cx: &mut TestAppContext) {
        cx.simulate_window_resize(self.window, size);
        // The size of the lists is known only after a first frame.
        self.frame(cx);
    }

    fn row_place(&self, id: (&'static str, usize), cx: &mut TestAppContext) -> Bounds<Pixels> {
        self.frame(cx);
        self.window(cx, |window, _| window.find(id).bounds())
    }

    /// How far the whole content goes. First up: it can still be where the last size has left it.
    fn moved_by_the_wheel(&self, cx: &mut TestAppContext) -> Pixels {
        let [top, bottom] = [9., -9.].map(|lines| {
            // Under it is none of the lists.
            let position = self.bounds_of("setup-changes-label", cx).center();
            let wheel = ScrollEvent {
                position,
                delta: ScrollDelta::Lines(point(0., lines)),
                ..Default::default()
            };
            VisualTestContext::from_window(self.window, cx).simulate_event(wheel);
            self.bounds_of("agent-setup", cx).top()
        });
        top - bottom
    }

    /// Whether something is painted where the scrollbar of this list is, and moves in it.
    fn has_bar(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        let list = self.bounds_of(id, cx);
        self.window(cx, |window, _| {
            let scale = window.scale_factor();
            window.painted_quads().iter().any(|quad| {
                let place = quad.bounds.map(|side| px(side.as_f32() / scale));
                !quad.background.is_transparent()
                    && place.left() >= list.right() - Scrollbar::width()
                    && place.right() <= list.right()
                    && place.top() >= list.top()
                    && place.bottom() <= list.bottom()
                    && place.size.height > px(8.)
                    && place.size.height < list.size.height
            })
        })
    }
}

/// Windows hides the bars until the pointer is over the list.
#[gpui_kit::test]
async fn more_agents_than_fit_are_told(cx: &mut TestAppContext) {
    for (agents, words) in [(&ALL[..], "5 agents found"), (&ALL[..1], "1 agent found")] {
        let mut host = Host::of(agents);
        // A second folder is no second agent.
        host.all.push(Settings {
            folder: "/home/ann/.claude-work".into(),
            ..Settings::new(Agent::Claude)
        });
        let (fixture, _, _server, _) = setting_up(&host, cx).await;
        cx.update(|cx| Theme::set_scrollbar_mode(ScrollbarMode::Hover, cx));
        for size in [MIN_SIZE, size(px(1274.), px(600.))] {
            fixture.resize(size, cx);
            let texts = fixture.texts(cx);
            assert!(texts.contains(words), "{words}\n\n{texts}");
            for list in ["setup-content", "setup-changes"] {
                assert!(fixture.has_bar(list, cx), "{list} at {size:?}");
            }
        }
    }
}

#[gpui_kit::test]
async fn the_first_agent_is_in_view(cx: &mut TestAppContext) {
    let host = Host::of(&ALL);
    for problem in [false, true] {
        let (fixture, _, _server, wire) = setting_up(&host, cx).await;
        fixture.resize(MIN_SIZE, cx);
        if problem {
            fixture.choose("setup-write", cx);
            wire.say(&|_| Err(ExecError::NoChannel), cx);
            assert!(fixture.has("setup-problem", cx));
        }
        let list = fixture.bounds_of("setup-content", cx);
        let count = fixture.bounds_of("setup-count", cx);
        for place in [count, fixture.row_place(("setup-row", 0), cx)] {
            assert!(
                place.top() >= list.top() && place.bottom() <= list.bottom(),
                "{place:?} in {list:?}, {problem}"
            );
        }
    }
}

/// The agents get what is left under the window, and the buttons stay on the screen.
#[gpui_kit::test]
async fn the_window_is_as_high_as_it_can_be(cx: &mut TestAppContext) {
    let (fixture, _, _server, _) = setting_up(&Host::of(&ALL), cx).await;
    for height in [400., 500., 600., 800., 1000.] {
        fixture.resize(size(px(1274.), px(height)), cx);
        let button = fixture.bounds_of("setup-write", cx);
        let left = px(height) - button.bottom();
        assert!(left >= px(16.) && left <= px(64.), "{left:?} of {height}");
    }
}

/// It has no end: with the title in more lines the buttons are still there.
#[gpui_kit::test]
async fn a_long_name_takes_no_room_from_the_buttons(cx: &mut TestAppContext) {
    let host = Host::of(&ALL);
    let (fixture, id, _server, wire) = setting_up(&host, cx).await;
    fixture.click("setup-close", cx);
    fixture.settle(cx);
    let name = "WWWW ".repeat(200).trim_end().to_owned();
    fixture.run(Command::Rename { id, name }, cx);
    fixture.update(cx, |main, window, cx| main.set_up_agents(id, window, cx));
    host.found(&wire, cx);
    for height in [400., 600.] {
        fixture.resize(size(px(640.), px(height)), cx);
        assert_eq!(fixture.moved_by_the_wheel(cx), px(0.), "{height}");
        let dialog = fixture.bounds_of("surface", cx);
        let button = fixture.bounds_of("setup-write", cx);
        assert!(dialog.bottom() <= px(height - 16.), "{dialog:?}");
        assert!(button.bottom() <= dialog.bottom() - px(16.), "{button:?}");
        let agents = fixture.bounds_of("setup-content", cx);
        assert!(agents.size.height > px(40.), "{agents:?}");
    }
}

/// The dialog of the kit scrolls by itself if its content is higher than its room: then there is a
/// second scrollbar, and the wheel moves everything.
#[gpui_kit::test]
async fn only_the_lists_scroll(cx: &mut TestAppContext) {
    let host = Host::of(&ALL);
    let mut wrong = Vec::new();
    for says in [None, Some("setup-progress"), Some("setup-problem")] {
        let (fixture, _, _server, wire) = setting_up(&host, cx).await;
        if says.is_some() {
            fixture.choose("setup-write", cx);
        }
        if says == Some("setup-problem") {
            wire.say(&|_| Err(ExecError::NoChannel), cx);
        }
        for (width, height) in [(640., 400.), (640., 560.), (1274., 701.), (1480., 1000.)] {
            fixture.resize(size(px(width), px(height)), cx);
            assert!(says.is_none_or(|says| fixture.has(says, cx)), "{says:?}");
            let moved = fixture.moved_by_the_wheel(cx);
            if moved != px(0.) {
                wrong.push((width, height, says, moved));
            }
        }
    }
    assert_eq!(wrong, []);
}

/// The words about the end stand at the beginning of the list.
#[gpui_kit::test]
async fn the_end_of_a_change_is_in_view(cx: &mut TestAppContext) {
    for goal in ["goal-set-up", "goal-remove"] {
        let is_removal = goal == "goal-remove";
        let (before, mut after) = match is_removal {
            true => (Host::of(&ALL).with_all(), Host::of(&ALL).with_all()),
            false => (Host::of(&ALL), Host::of(&ALL).with_all()),
        };
        if is_removal {
            after.all.iter_mut().for_each(Settings::remove);
            after.script = None;
        }
        let (fixture, _, _server, wire) = setting_up(&before, cx).await;
        fixture.click(goal, cx);
        fixture.resize(MIN_SIZE, cx);
        let start = fixture.row_place(("setup-row", 0), cx).top();
        for _ in 0..9 {
            fixture.press("pagedown", cx);
        }
        assert!(fixture.row_place(("setup-row", 0), cx).top() < start);
        fixture.choose("setup-write", cx);
        let done = ["W0:DONE", "W1:DONE", "W2:DONE", "W3:DONE", "W4:DONE"];
        wire.say(&|n| Ok(written(n, &done)), cx);
        after.found(&wire, cx);
        let list = fixture.bounds_of("setup-content", cx);
        for index in 0..5 {
            let words = fixture.row_place(("setup-outcome", index), cx);
            assert!(
                words.top() >= list.top() && words.bottom() <= list.bottom(),
                "{goal}: {index} at {words:?} in {list:?}"
            );
        }
    }
}
