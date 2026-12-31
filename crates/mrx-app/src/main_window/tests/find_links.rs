//! The search and the web links of one terminal.

use gpui_kit::{Bounds, Modifiers, Pixels, Quad, VisualTestContext, rgb};

use super::find::{OPEN, showing};
use super::*;

const LINK: &str = "https://example.com/ab";

#[gpui_kit::test]
async fn a_link_under_the_field_is_out_of_reach(cx: &mut TestAppContext) {
    let (fixture, _line) = showing("", cx).await;
    fixture.press(OPEN, cx);
    let bar: Bounds<Pixels> = fixture.window(cx, |window, _| window.find("find-bar").bounds());
    let view = fixture
        .main
        .read_with(cx, |main, _| main.tabs.active_tab().unwrap().view.clone());
    let col = (0..200).find(|col| {
        let at = view.read_with(cx, |view, _| view.middle_of(*col, 0));
        bar.contains(&at)
    });
    let col = col.expect("the field is over the first row");
    fixture.draws(&format!("\x1b[1;{}H{LINK}", col - 1), cx);
    // The link begins two cells beside the field.
    for (is_open, col, opened) in [
        (true, col + 2, None),
        (true, col - 2, Some(LINK)),
        (false, col + 2, Some(LINK)),
    ] {
        if !is_open {
            fixture.click("find-close", cx);
            fixture.draws("", cx);
        }
        let at = fixture.hover_cell(col, 0, cx);
        let address = view.read_with(cx, |view, _| {
            view.link_address()
                .map(|address| address.as_str().to_owned())
        });
        assert_eq!(address.as_deref(), opened, "{is_open} {col}");
        VisualTestContext::from_window(fixture.window, cx).simulate_click(at, Modifiers::control());
        assert_eq!(cx.opened_url().as_deref(), opened, "{is_open} {col}");
        fixture.hover_cell(0, 10, cx);
    }
}

#[gpui_kit::test]
async fn a_link_and_the_marks_are_drawn_together(cx: &mut TestAppContext) {
    let (fixture, _line) = showing(&format!("{LINK} ab"), cx).await;
    fixture.press(OPEN, cx);
    fixture.find("ab", cx);
    fixture.draws("", cx);
    fixture.hover_cell(1, 0, cx);
    fixture.frame(cx);
    let view = fixture
        .main
        .read_with(cx, |main, _| main.tabs.active_tab().unwrap().view.clone());
    let (quads, scale) = fixture.window(cx, |window, _| {
        (window.painted_quads(), window.scale_factor())
    });
    let middle = |col, row| view.read_with(cx, |view, _| view.middle_of(col, row));
    let column = |col, what: &dyn Fn(&Quad) -> bool| {
        let x = middle(col, 0).x.scale(scale);
        let is_at = |quad: &&Quad| quad.bounds.left() < x && x < quad.bounds.right();
        quads.iter().filter(is_at).any(what)
    };
    let [row, next_row] = [0, 1].map(|row| middle(0, row).y.scale(scale));
    let has = |color: u32| {
        move |quad: &Quad| {
            let is_in_row = quad.bounds.top() < row && row < quad.bounds.bottom();
            is_in_row && quad.background == rgb(color).into()
        }
    };
    // Thin, and in the color of the marked text.
    let is_line = |quad: &Quad| {
        quad.bounds.top() > row
            && quad.bounds.bottom() < next_row
            && quad.bounds.size.height < px(3.).scale(scale)
            && quad.background == rgb(0xffffff).into()
    };
    let last = LINK.len() as u16 - 1;
    // (column, marked, selected, underlined)
    for (col, marked, selected, underlined) in [
        (last, true, false, true),
        (last + 2, false, true, false),
        (last + 1, false, false, false),
    ] {
        assert_eq!(column(col, &has(0x7a4a00)), marked, "{col}");
        assert_eq!(column(col, &has(0x264f78)), selected, "{col}");
        assert_eq!(column(col, &is_line), underlined, "{col}");
    }
}
