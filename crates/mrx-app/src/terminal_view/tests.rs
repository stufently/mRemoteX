use std::cell::RefCell;

use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, TestAppContext, VisualTestContext, WindowOptions, px, size,
};

use super::*;

#[test]
fn grid_size_rounds_down_and_clamps() {
    let size = |cols, rows| GridSize { cols, rows };
    assert_eq!(grid_size(805.0, 490.0, 8.0, 20.0), size(100, 24));
    assert_eq!(grid_size(0.0, 0.0, 8.0, 20.0), size(2, 1));
    assert_eq!(grid_size(-50.0, -50.0, 8.0, 20.0), size(2, 1));
    assert_eq!(grid_size(805.0, 490.0, 0.0, 0.0), size(2, 1));
    assert_eq!(grid_size(0.0, 0.0, 0.0, 0.0), size(2, 1));
    assert_eq!(grid_size(f32::NAN, f32::INFINITY, 8.0, 20.0), size(2, 1));
}

#[test]
fn sink_marks_dirty_and_returns_replies() {
    let shared = SharedTerminal::new(TerminalModel::new(GridSize::new(80, 24), 100));
    let (mut sink, mut events) = ViewSink::new(shared.clone());

    let reply = sink.on_output(b"\x1b[c");
    assert!(reply.starts_with(b"\x1b[?"), "{reply:?}");
    assert!(shared.dirty.load(Ordering::Acquire));

    sink.on_output("привет".as_bytes());
    assert_eq!(shared.model.lock().screen().line_text(0), "привет");

    sink.on_event(SessionEvent::Connected);
    assert!(matches!(events.try_recv(), Ok(SessionEvent::Connected)));
}

#[test]
fn flood_lets_the_window_look_at_the_model() {
    let shared = SharedTerminal::new(TerminalModel::new(GridSize::new(120, 40), 1000));
    let (mut sink, _events) = ViewSink::new(shared.clone());
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let flood = std::thread::spawn(move || {
        let output = b"y\r\n".repeat(5000);
        while !stopped.load(Ordering::Relaxed) {
            sink.on_output(&output);
        }
    });
    let start = Instant::now();
    let limit = Duration::from_secs(5);
    let looks = (0..100)
        .take_while(|_| {
            drop(shared.model.lock().screen());
            // The window does other work between two frames.
            std::thread::sleep(Duration::from_millis(1));
            start.elapsed() < limit
        })
        .count();
    stop.store(true, Ordering::Relaxed);
    flood.join().unwrap();
    assert_eq!(looks, 100);
}

#[test]
fn pace_allows_60_frames_per_second() {
    let start = Instant::now();
    // (time between frames, redraws in 10 seconds)
    for (interval, expected) in [
        (16_667, 599..=601),
        (6_944, 470..=601),
        (100_000, 100..=100),
    ] {
        let mut pace = Pace::default();
        let frames = 10_000_000 / interval;
        let redraws = (0..frames)
            // Late by up to 1 ms.
            .map(|i| start + Duration::from_micros(i * interval + i % 5 * 250))
            .filter(|now| pace.ready(*now))
            .count();
        assert!(expected.contains(&redraws), "{interval}: {redraws}");
    }
}

#[test]
fn wheel_collects_parts_of_a_line() {
    let mut wheel = Wheel::default();
    assert_eq!(
        [0.5, 0.25, 0.5, 3.0].map(|lines| wheel.turn(lines)),
        [0, 0, 1, 3]
    );
    assert_eq!(wheel.turn(-1.5), -1);
    assert_eq!(wheel.turn(f32::INFINITY), 0);
    assert_eq!(wheel.turn(f32::NAN), 0);
}

#[derive(Clone, Default)]
struct Recorder {
    sent: Rc<RefCell<Vec<u8>>>,
    sizes: Rc<RefCell<Vec<PtySize>>>,
}

impl Remote for Recorder {
    fn send(&self, bytes: Vec<u8>) {
        self.sent.borrow_mut().extend(bytes);
    }

    fn resize(&self, size: PtySize) {
        self.sizes.borrow_mut().push(size);
    }
}

impl Recorder {
    fn take(&self) -> String {
        String::from_utf8(self.sent.take()).unwrap()
    }
}

/// A focused view in a window with the same root as in the application.
struct Fixture {
    window: AnyWindowHandle,
    view: Entity<TerminalView>,
    shared: Arc<SharedTerminal>,
    remote: Recorder,
}

impl Fixture {
    /// A point in the terminal.
    const INSIDE: Point<Pixels> = Point {
        x: px(50.),
        y: px(50.),
    };

    async fn new(cx: &mut TestAppContext) -> Self {
        let shared = SharedTerminal::new(TerminalModel::new(GridSize::new(80, 24), 100));
        let remote = Recorder::default();
        let session = Box::new(remote.clone());
        let model = shared.clone();
        let opened = cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| TerminalView::with_remote(model, session, cx))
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

    fn update<R>(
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
    fn press(&self, keys: &[&str], cx: &mut TestAppContext) -> String {
        for key in keys {
            self.update(cx, |_, window, cx| window.press(key, cx));
        }
        self.remote.take()
    }

    fn visual(&self, cx: &TestAppContext) -> VisualTestContext {
        VisualTestContext::from_window(self.window, cx)
    }

    fn click(&self, button: MouseButton, cx: &TestAppContext) {
        let mut cx = self.visual(cx);
        cx.simulate_mouse_down(Self::INSIDE, button, Modifiers::none());
        cx.simulate_mouse_up(Self::INSIDE, button, Modifiers::none());
    }

    fn output(&self, text: &str) {
        ViewSink::new(self.shared.clone())
            .0
            .on_output(text.as_bytes());
    }

    /// Runs one frame of the display. Returns the first line on the screen.
    fn frame(&self, cx: &mut TestAppContext) -> String {
        std::thread::sleep(Pace::FRAME);
        self.update(cx, |_, window, cx| window.simulate_next_frame(cx));
        self.view.read_with(cx, |view, _| view.screen.line_text(0))
    }
}

#[gpui_kit::test]
async fn control_keys_pass_the_root_of_the_window(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for (key, bytes) in [
        ("tab", "\t"),
        ("shift-tab", "\x1b[Z"),
        ("ctrl-c", "\x03"),
        ("ctrl-с", "\x03"),
        ("enter", "\r"),
        ("escape", "\x1b"),
        ("up", "\x1b[A"),
        ("alt-b", "\x1bb"),
        ("ctrl-tab", ""),
        ("ctrl-shift-tab", ""),
        ("alt-f4", ""),
    ] {
        assert_eq!(fixture.press(&[key], cx), bytes, "{key}");
    }
}

#[gpui_kit::test]
async fn keys_follow_the_current_mode_and_not_the_drawn_one(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    // No frame is drawn between the output and the keys.
    fixture.output("\x1b[?1h");
    let keys = ["up", "home", "end"];
    assert_eq!(fixture.press(&keys, cx), "\x1bOA\x1bOH\x1bOF");
    fixture.frame(cx);
    fixture.output("\x1b[?1l");
    assert_eq!(fixture.press(&keys, cx), "\x1b[A\x1b[H\x1b[F");
}

#[gpui_kit::test]
async fn typed_text_is_sent_once(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.update(cx, |_, window, cx| window.input("hi, Привет 1", cx));
    assert_eq!(fixture.remote.take(), "hi, Привет 1");
}

#[gpui_kit::test]
async fn composed_text_is_sent_only_when_ready(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.output("\x1b[3;5H");
    fixture.frame(cx);
    fixture.update(cx, |view, window, cx| {
        let bounds = Bounds::new(Default::default(), size(px(800.), px(600.)));
        let mut input = TestInput::new(ElementInputHandler::new(bounds, view.clone()), window);
        input.compose_text(None, "に", None, cx);
        input.compose_text(None, "にほん", None, cx);
        assert_eq!(input.marked_text_range(cx), Some(0..3));
        assert_eq!(view.read(cx).preedit, "にほん");
        assert_eq!(view.read(cx).input_cell(), (4, 2));
        assert_eq!(fixture.remote.take(), "");

        input.commit_text("日本", cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(fixture.remote.take(), "日本");

        // Windows ends a cancelled composition with an empty text.
        input.compose_text(None, "に", None, cx);
        input.commit_text("", cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(fixture.remote.take(), "");
    });
}

#[gpui_kit::test]
async fn paste_of_several_lines_asks_first(cx: &mut TestAppContext) {
    for paste in ["ctrl-shift-v", "shift-insert"] {
        pastes_and_asks_first(paste, cx).await;
    }
}

async fn pastes_and_asks_first(paste: &str, cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let clipboard = |text: &str, cx: &mut TestAppContext| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
    };
    let asks = |cx: &mut TestAppContext| {
        fixture.update(cx, |_, window, cx| {
            use gpui_kit::component::WindowExt as _;
            window.has_active_dialog(cx)
        })
    };
    clipboard("one line", cx);
    assert_eq!(fixture.press(&[paste], cx), "one line");
    assert!(!asks(cx));

    clipboard("rm a\nrm b\n", cx);
    for key in ["enter", "space", "escape"] {
        assert_eq!(fixture.press(&[paste], cx), "");
        assert!(asks(cx), "{key}");
        assert_eq!(fixture.press(&[key], cx), "", "{key}");
        assert!(!asks(cx), "{key}");
        // The terminal has the focus again.
        assert_eq!(fixture.press(&["ctrl-c"], cx), "\x03", "{key}");
    }

    // "Cancel" has the focus, and "Paste" is the next button.
    let keys = [paste, "tab", "space"];
    assert_eq!(fixture.press(&keys, cx), "rm a\rrm b\r");
    assert!(!asks(cx));

    fixture.press(&[paste], cx);
    fixture.update(cx, |_, window, cx| window.render_frame(cx));
    fixture.update(cx, |_, window, cx| window.click("paste-confirm", cx));
    assert_eq!(fixture.remote.take(), "rm a\rrm b\r");
    assert!(!asks(cx));

    fixture.output("\x1b[?2004h");
    fixture.frame(cx);
    let pasted = "\x1b[200~rm a\rrm b\r\x1b[201~";
    assert_eq!(fixture.press(&[paste], cx), pasted);
    fixture.click(MouseButton::Right, cx);
    assert_eq!(fixture.remote.take(), pasted);
}

/// Copies two lines and gives what the program gets if it takes pastes as a whole.
fn copy_two_lines(cx: &mut TestAppContext) -> &'static str {
    cx.write_to_clipboard(ClipboardItem::new_string("rm a\nrm b\n".into()));
    "\x1b[200~rm a\rrm b\r\x1b[201~"
}

#[gpui_kit::test]
async fn paste_asks_by_the_current_mode_and_not_by_the_drawn_one(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let whole = copy_two_lines(cx);
    // No frame is drawn between the output and the keys.
    fixture.output("\x1b[?2004h");
    assert_eq!(fixture.press(&["ctrl-shift-v"], cx), whole);
    fixture.frame(cx);
    fixture.output("\x1b[?2004l");
    assert_eq!(fixture.press(&["ctrl-shift-v"], cx), "", "a shell runs it");
    assert_eq!(fixture.press(&["tab", "space"], cx), "rm a\rrm b\r");
}

#[gpui_kit::test]
async fn confirmed_paste_uses_the_mode_of_that_moment(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let whole = copy_two_lines(cx);
    assert_eq!(fixture.press(&["ctrl-shift-v"], cx), "");
    fixture.output("\x1b[?2004h");
    assert_eq!(fixture.press(&["tab", "space"], cx), whole);
}

#[gpui_kit::test]
async fn new_size_is_sent_only_when_the_grid_changes(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let resize = |width: f32, height: f32, cx: &mut TestAppContext| {
        cx.simulate_window_resize(fixture.window, size(px(width), px(height)));
        fixture.update(cx, |_, window, cx| window.render_frame(cx));
        fixture.remote.sizes.take()
    };
    let cell = fixture.view.read_with(cx, |view, _| view.cell);
    let (width, height) = (f32::from(cell.width), f32::from(cell.height));
    resize(width * 100.5, height * 30.5, cx);
    assert_eq!(resize(width * 100.9, height * 30.1, cx), []);
    let expected = PtySize { cols: 90, rows: 30 };
    assert_eq!(resize(width * 90.5, height * 30.5, cx), [expected]);
    assert_eq!(fixture.shared.model.lock().size(), GridSize::new(90, 30));
    let expected = PtySize { cols: 2, rows: 1 };
    assert_eq!(resize(1., 1., cx), [expected]);
}

#[gpui_kit::test]
async fn a_settled_terminal_keeps_no_unused_memory(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let mut settle = |size| fixture.view.update(cx, |view, _| view.settle(size));
    let wider = GridSize::new(131, 41);
    assert!(settle(wider));
    assert_eq!(fixture.shared.model.lock().size(), wider);
    assert!(!fixture.shared.model.lock().free_unused(), "free already");
    assert!(!settle(wider), "nothing to do");
}

#[gpui_kit::test]
async fn a_font_without_a_size_keeps_the_grid(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let area = size(px(800.), px(600.));
    let good = size(px(8.), px(20.));
    let fit = |cell, cx: &mut TestAppContext| {
        let update = |view: &Entity<TerminalView>, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.fit(area, cell, cx))
        };
        let drawn = fixture.update(cx, update);
        (drawn, fixture.shared.model.lock().size())
    };
    let grid = GridSize::new(100, 30);
    assert_eq!(fit(good, cx), (good, grid));
    fixture.remote.sizes.take();
    for bad in [
        size(px(0.), px(20.)),
        size(px(8.), px(0.)),
        size(px(-8.), px(20.)),
        size(px(f32::NAN), px(20.)),
        size(px(8.), px(f32::INFINITY)),
    ] {
        assert_eq!(fit(bad, cx), (good, grid), "{bad:?}");
    }
    assert_eq!(fixture.remote.sizes.take(), []);
}

#[gpui_kit::test]
async fn only_new_output_redraws_a_visible_terminal(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let redraws = Rc::new(RefCell::new(0));
    let counter = redraws.clone();
    let observer = |cx: &mut App| cx.observe(&fixture.view, move |_, _| *counter.borrow_mut() += 1);
    let _subscription = cx.update(observer);

    fixture.output("first");
    assert_eq!(fixture.frame(cx), "first");
    assert_eq!(redraws.take(), 1);
    for _ in 0..3 {
        fixture.frame(cx);
    }
    assert_eq!(redraws.take(), 0);

    let set_visible = |visible, cx: &mut TestAppContext| {
        fixture.update(cx, |view, window, cx| {
            view.update(cx, |view, cx| view.set_visible(visible, cx));
            window.render_frame(cx);
        });
    };
    set_visible(false, cx);
    fixture.output(" second");
    assert_eq!(fixture.frame(cx), "first");
    set_visible(true, cx);
    assert_eq!(fixture.frame(cx), "first second");
    fixture.output(" third");
    assert_eq!(fixture.frame(cx), "first second third");
}

#[gpui_kit::test]
async fn input_returns_to_the_last_lines(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let lines: Vec<_> = (1..=500).map(|line| line.to_string()).collect();
    fixture.output(&lines.join("\r\n"));
    let bottom = fixture.frame(cx);

    let wheel = ScrollDelta::Lines(Point { x: 0., y: 3. });
    let event = ScrollEvent {
        position: Fixture::INSIDE,
        delta: wheel,
        ..Default::default()
    };
    fixture.visual(cx).simulate_event(event);
    let above = fixture.frame(cx);
    let number = |line: &str| line.parse::<u32>().unwrap();
    assert_eq!(number(&above) + 3, number(&bottom));
    // The cursor stays with its line, below the view.
    assert_eq!(
        fixture.view.read_with(cx, |view, _| view.screen.cursor),
        None
    );

    assert_eq!(fixture.press(&["enter"], cx), "\r");
    assert_eq!(fixture.frame(cx), bottom);
}

#[gpui_kit::test]
async fn cursor_shows_where_the_keyboard_goes(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let cursor = |cx: &mut TestAppContext| {
        fixture.update(cx, |view, window, cx| view.read(cx).overlay(window).cursor)
    };
    assert_eq!(cursor(cx), Cursor::Block);
    fixture.update(cx, |_, window, cx| window.blur(cx));
    assert_eq!(cursor(cx), Cursor::Outline);
    fixture.click(MouseButton::Left, cx);
    assert_eq!(cursor(cx), Cursor::Block);
    fixture.visual(cx).deactivate_window();
    assert_eq!(cursor(cx), Cursor::Outline);
}
