//! A terminal in a test window.

use std::cell::RefCell;

use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext,
    WindowOptions, px,
};
use mrx_ssh::PtySize;
use mrx_term::{Offers, TerminalModel};

use super::*;

#[derive(Clone, Default)]
pub(super) struct Recorder {
    pub(super) sent: Rc<RefCell<Vec<u8>>>,
    pub(super) sizes: Rc<RefCell<Vec<PtySize>>>,
}

impl Remote for Recorder {
    fn send(&self, bytes: Vec<u8>) {
        self.sent.borrow_mut().extend(bytes);
    }

    fn resize(&self, size: PtySize) {
        self.sizes.borrow_mut().push(size);
    }

    fn close(&self) {}
}

impl Recorder {
    pub(super) fn take(&self) -> String {
        String::from_utf8(self.sent.take()).unwrap()
    }
}

/// A focused view in a window with the same root as in the application.
pub(super) struct Fixture {
    pub(super) window: AnyWindowHandle,
    pub(super) view: Entity<TerminalView>,
    pub(super) shared: Arc<SharedTerminal>,
    pub(super) remote: Recorder,
}

impl Fixture {
    /// A point in the terminal.
    pub(super) const INSIDE: Point<Pixels> = Point {
        x: px(50.),
        y: px(50.),
    };

    pub(super) async fn new(cx: &mut TestAppContext) -> Self {
        let shared = SharedTerminal::new(TerminalModel::new(
            GridSize::new(80, 24),
            100,
            Offers::default(),
        ));
        let remote = Recorder::default();
        let session: Rc<dyn Remote> = Rc::new(remote.clone());
        let model = shared.clone();
        let opened = cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| {
                    let mut view = TerminalView::new(model, cx);
                    view.attach(Some(session), cx);
                    view.take_input();
                    view
                })
            })
        });
        let (window, view) = opened.await.unwrap();
        let fixture = Self {
            window,
            view,
            shared,
            remote,
        };
        cx.run_until_parked();
        fixture.update(cx, |view, window, cx| {
            view.update(cx, |view, cx| view.focus.focus(window, cx));
            window.render_frame(cx);
        });
        fixture
    }

    pub(super) fn update<R>(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&Entity<TerminalView>, &mut Window, &mut App) -> R,
    ) -> R {
        let update = |_, window: &mut Window, cx: &mut App| f(&self.view, window, cx);
        let result = cx.update_window(self.window, update).unwrap();
        cx.run_until_parked();
        result
    }

    /// Presses the keys and returns what the session got.
    pub(super) fn press(&self, keys: &[&str], cx: &mut TestAppContext) -> String {
        for key in keys {
            self.update(cx, |_, window, cx| window.press(key, cx));
        }
        self.remote.take()
    }

    pub(super) fn visual(&self, cx: &TestAppContext) -> VisualTestContext {
        VisualTestContext::from_window(self.window, cx)
    }

    pub(super) fn click(&self, button: MouseButton, cx: &TestAppContext) {
        let mut cx = self.visual(cx);
        cx.simulate_mouse_down(Self::INSIDE, button, Modifiers::none());
        cx.simulate_mouse_up(Self::INSIDE, button, Modifiers::none());
    }

    pub(super) fn output(&self, text: &str) {
        ViewSink::<mrx_ssh::SessionEvent>::new(self.shared.clone())
            .0
            .on_output(text.as_bytes());
    }

    /// Runs one frame of the display. Returns the first line on the screen.
    pub(super) fn frame(&self, cx: &mut TestAppContext) -> String {
        std::thread::sleep(Pace::FRAME);
        self.update(cx, |_, window, cx| window.simulate_next_frame(cx));
        self.view.read_with(cx, |view, _| view.screen.line_text(0))
    }
}
