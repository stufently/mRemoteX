//! The mouse in the window: who gets it and what goes to the clipboard.

use gpui_kit::{
    ClipboardItem, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, TestAppContext, point,
};

use super::Fixture;

mod copying;
mod links;
mod program;
mod selection;
mod wheel;

const OLD: &str = "from another program";

/// The place of the pointer in cells: 2.2 is in the left half of the third column.
type Cells = (f32, f32);

/// A program that takes the mouse, with the usual encoding.
const DRAG: &str = "\x1b[?1002h\x1b[?1006h";

impl Fixture {
    fn point(&self, (col, row): Cells, cx: &TestAppContext) -> Point<Pixels> {
        let cell = self.view.read_with(cx, |view, _| view.cell);
        point(cell.width * col, cell.height * row)
    }

    fn down(&self, button: MouseButton, at: Cells, clicks: usize, cx: &TestAppContext) {
        self.down_with(Modifiers::none(), button, at, clicks, cx);
    }

    fn down_with(
        &self,
        modifiers: Modifiers,
        button: MouseButton,
        at: Cells,
        click_count: usize,
        cx: &TestAppContext,
    ) {
        self.visual(cx).simulate_event(MouseDownEvent {
            button,
            position: self.point(at, cx),
            modifiers,
            click_count,
            first_mouse: false,
        });
    }

    fn move_to(&self, held: Option<MouseButton>, at: Cells, cx: &TestAppContext) {
        self.visual(cx).simulate_event(MouseMoveEvent {
            position: self.point(at, cx),
            pressed_button: held,
            modifiers: Modifiers::none(),
        });
    }

    fn up(&self, button: MouseButton, at: Cells, cx: &TestAppContext) {
        self.visual(cx).simulate_event(MouseUpEvent {
            button,
            position: self.point(at, cx),
            modifiers: Modifiers::none(),
            click_count: 1,
        });
    }

    /// Selects with the left button.
    fn drag(&self, from: Cells, to: Cells, cx: &TestAppContext) {
        self.down(MouseButton::Left, from, 1, cx);
        self.move_to(Some(MouseButton::Left), to, cx);
        self.up(MouseButton::Left, to, cx);
    }

    /// Turns the wheel as Windows reports it: with Shift, it is a horizontal one.
    fn wheel(&self, lines: f32, modifiers: Modifiers, cx: &TestAppContext) {
        let delta = if modifiers.shift {
            point(lines, 0.)
        } else {
            point(0., lines)
        };
        self.visual(cx).simulate_event(ScrollEvent {
            position: self.point((4.5, 2.5), cx),
            delta: ScrollDelta::Lines(delta),
            modifiers,
            ..Default::default()
        });
    }

    /// The text of the first line that is drawn as selected.
    fn highlighted(&self, cx: &mut TestAppContext) -> String {
        self.frame(cx);
        self.view.read_with(cx, |view, _| {
            let runs = view.screen.lines[0].iter();
            let runs = runs.filter(|run| run.style.selected);
            runs.map(|run| run.text.as_str()).collect()
        })
    }
}

fn copied(cx: &TestAppContext) -> String {
    let text = cx.read_from_clipboard().and_then(|item| item.text());
    text.unwrap_or_default()
}

/// A terminal that shows this, and a clipboard with something else.
async fn showing(output: &str, cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::new(cx).await;
    fixture.output(output);
    fixture.frame(cx);
    cx.write_to_clipboard(ClipboardItem::new_string(OLD.into()));
    fixture
}
