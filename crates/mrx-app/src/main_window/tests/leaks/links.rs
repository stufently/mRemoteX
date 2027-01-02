//! A link with the password in its address. The window shows it to the person who points at it, so
//! nothing here prints what the window has: only what goes elsewhere counts.

use gpui_kit::{Modifiers, VisualTestContext};
use mrx_term::{Doubt, WebAddress};

use super::super::*;
use super::{SECRET, tell};

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.click_tab(0, cx);
    let address = WebAddress::parse(&format!("https://example.com/?token={SECRET}")).unwrap();
    let address = address.as_str().to_owned();
    // The text of the second one is another address, so the window asks.
    for (text, asks) in [("here", false), ("example.org", true)] {
        fixture.draws(
            &format!("\x1b[H\x1b[2J\x1b]8;;{address}\x07{text}\x1b]8;;\x07"),
            cx,
        );
        let at = fixture.hover_cell(1, 0, cx);
        let mut visual = VisualTestContext::from_window(fixture.window, cx);
        visual.simulate_click(at, Modifiers::control());
        fixture.frame(cx);
        assert!(fixture.has_dialog(cx) == asks);
        if asks {
            fixture.choose("open-link", cx);
        }
        assert!(cx.opened_url().as_deref() == Some(address.as_str()));
        fixture.hover_cell(20, 10, cx);
    }
    for doubt in [
        Doubt::MayBeCut,
        Doubt::OtherText,
        Doubt::Joined,
        Doubt::NoScheme,
    ] {
        let copied = strings::doubtful_link_copied(doubt);
        tell(
            "link",
            format!("{doubt:?} {} {copied}", strings::link_doubt(doubt)),
        );
    }
    // GPUI writes an address that it could not open into the log. There must be nobody who reads it.
    assert_eq!(log::max_level(), log::LevelFilter::Off);
}
