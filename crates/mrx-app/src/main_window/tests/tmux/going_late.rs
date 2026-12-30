//! The pane for a tab whose client is not there yet.

use super::going::{CODEX, OURS, alone};
use super::listed::listed;
use super::*;

/// The tab is there already, and somebody wants more of it.
#[gpui_kit::test]
async fn a_tab_that_connects_gets_the_pane_in_time(cx: &mut TestAppContext) {
    for has_begun in [false, true] {
        let (fixture, _, _server, wire) = listed(&alone(), cx).await;
        let row = fixture.rows(cx)[1].clone();
        fixture.double_click_row(&row, cx);
        let client = fixture.wire(1, cx);
        fixture.event(1, SessionEvent::LoggedIn, cx);
        if has_begun {
            client.find(&alone(), cx);
        }
        fixture.show_tab(0, cx);
        fixture.double_click_row(CODEX, cx);
        assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(1)));
        if !has_begun {
            client.find(&alone(), cx);
        }
        assert_eq!(client.pane_of_client(), (!has_begun).then_some(301));
        assert_eq!(wire.polls(), 0);
        fixture.event(1, SessionEvent::Connected, cx);
        assert_eq!(wire.polls(), usize::from(has_begun));
        if has_begun {
            assert_eq!(wire.wanted_pane(), Some(301));
        }
    }
}

/// Much later the same tab connects for another reason.
#[gpui_kit::test]
async fn a_lost_connection_forgets_the_pane(cx: &mut TestAppContext) {
    let (fixture, _, _server, _wire) = listed(&alone(), cx).await;
    fixture.double_click_row(CODEX, cx);
    fixture.lose(1, cx);
    let row = fixture.rows(cx)[1].clone();
    let (_, client) = fixture.client(&row, OURS, &alone(), cx);
    assert_eq!(client.pane_of_client(), None);
}
