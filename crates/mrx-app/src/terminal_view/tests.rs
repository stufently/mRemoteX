mod fixture;
mod frame;
mod ime;
mod mouse;
mod own_lines;
mod paste;
mod picture;
mod search;

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use gpui_kit::{MouseButton, Point, ScrollDelta, ScrollEvent, TestAppContext};
use mrx_ssh::{SessionEvent, SessionSink};
use mrx_term::{Offers, TerminalModel};

use super::grid::grid_size;
use super::paint::Cursor;
use super::*;
use fixture::Fixture;
use wheel::Unit;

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
    let shared = SharedTerminal::new(TerminalModel::new(
        GridSize::new(80, 24),
        100,
        Offers::default(),
    ));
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
    let shared = SharedTerminal::new(TerminalModel::new(
        GridSize::new(120, 40),
        1000,
        Offers::default(),
    ));
    let (mut sink, _events) = ViewSink::<SessionEvent>::new(shared.clone());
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
    let mut turn = |lines| wheel.turn(Unit::Lines, lines);
    assert_eq!([0.5, 0.25, 0.5, 3.0].map(&mut turn), [0, 0, 1, 3]);
    assert_eq!(turn(-1.5), -1);
    assert_eq!(turn(f32::INFINITY), 0);
    assert_eq!(turn(f32::NAN), 0);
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
