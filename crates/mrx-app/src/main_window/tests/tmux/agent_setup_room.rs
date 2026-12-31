//! What of the agents can be seen without scrolling, and that there are more of them.

use gpui_kit::component::Theme;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::{Bounds, Pixels, Size};
use mrx_core::Agent;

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
