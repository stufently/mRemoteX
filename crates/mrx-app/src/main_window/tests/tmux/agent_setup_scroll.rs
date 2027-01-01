//! The dialog of "Agent status…" as a whole never scrolls, and its buttons stay in it.

use gpui_kit::{Pixels, ScrollDelta, ScrollEvent, VisualTestContext, point};
use mrx_core::Command;

use super::agent_host::*;
use super::agent_setup_room::ALL;
use super::*;

impl Fixture {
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
