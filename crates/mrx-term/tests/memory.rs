//! Measures what a terminal keeps allocated, on every system in the same way.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use mrx_term::{GridSize, TerminalModel};

/// Counts the bytes of each thread: the tests run at the same time. The number can be
/// negative, because a thread also frees what another one has allocated.
struct Counting;

thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(added: usize, removed: usize) {
    let live = LIVE.get() + added as isize - removed as isize;
    LIVE.set(live);
    PEAK.set(PEAK.get().max(live));
}

// SAFETY: every call goes to the allocator of the system unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size(), 0);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        count(0, layout.size());
        unsafe { System.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // Both blocks can exist for a moment.
        count(size, 0);
        count(0, layout.size());
        unsafe { System.realloc(block, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const SCROLLBACK: usize = 10_000;

/// A terminal with a full scrollback of lines with so many characters, and the
/// allocated bytes before it was made.
fn full(cols: u16, rows: u16, line: usize) -> (TerminalModel, isize) {
    let before = LIVE.get();
    let mut model = TerminalModel::new(GridSize::new(cols, rows), SCROLLBACK, false);
    let line = format!("{}\r\n", "7".repeat(line));
    for _ in 0..SCROLLBACK + 100 {
        model.feed(line.as_bytes());
    }
    assert_eq!(model.history_len(), SCROLLBACK);
    (model, before)
}

/// Bytes of a full terminal that always had this size.
fn never_resized(cols: u16, rows: u16) -> isize {
    let (_model, before) = full(cols, rows, 10);
    LIVE.get() - before
}

/// `more` is the allowed excess in percent.
fn assert_size(before: isize, cols: u16, rows: u16, more: isize, case: &str) {
    let live = LIVE.get() - before;
    let expected = never_resized(cols, rows);
    assert!(
        live <= expected + expected * more / 100,
        "{case}: {live} bytes, {expected} without a resize"
    );
}

fn assert_no_waste(before: isize, cols: u16, rows: u16, case: &str) {
    assert_size(before, cols, rows, 2, case);
}

fn resize(model: &mut TerminalModel, cols: u16, rows: u16) {
    model.resize(GridSize::new(cols, rows));
    model.free_unused();
}

#[test]
fn one_more_column_costs_one_column() {
    let (mut model, before) = full(120, 28, 119);
    PEAK.set(LIVE.get());
    resize(&mut model, 121, 28);
    let peak = PEAK.get() - before;
    assert_no_waste(before, 121, 28, "one column");
    // The doubled rows and one copy.
    let limit = never_resized(121, 28) * 13 / 4;
    assert!(peak <= limit, "peak {peak}, limit {limit}");
}

#[test]
fn dragging_the_edge_of_the_window_wastes_nothing() {
    let (mut model, before) = full(120, 28, 119);
    let drag = (121..=146).chain((100..146).rev()).chain(101..=120);
    for (step, cols) in drag.enumerate() {
        let rows = 28 + step as u16 % 3;
        model.resize(GridSize::new(cols, rows));
        // Some steps come one after another, others rest.
        if [121, 133, 146, 100, 120].contains(&cols) {
            model.free_unused();
            assert_no_waste(before, cols, rows, &format!("step {step}, {cols} columns"));
        }
    }
}

#[test]
fn rewrapped_lines_waste_nothing() {
    for line in [119, 300, 1000] {
        let (mut model, before) = full(120, 28, line);
        for cols in [146, 100, 121, 60, 220, 80] {
            resize(&mut model, cols, 28);
            // Joined lines leave fewer of them: fill the scrollback again.
            for _ in model.history_len()..SCROLLBACK {
                model.feed(b"\r\n");
            }
            // A growing scrollback has up to 1000 lines in reserve.
            assert_size(
                before,
                cols,
                28,
                13,
                &format!("lines of {line}, {cols} columns"),
            );
        }
    }
}

#[test]
fn a_higher_window_keeps_no_lines_in_reserve() {
    let (mut model, before) = full(120, 28, 119);
    for rows in [30, 50, 20, 35] {
        resize(&mut model, 120, rows);
        assert_no_waste(before, 120, rows, &format!("{rows} lines"));
    }
}

#[test]
fn the_main_screen_wastes_nothing_behind_the_alternate_one() {
    let (mut model, before) = full(120, 28, 119);
    model.feed(b"\x1b[?1049hvim");
    for (cols, rows) in [(121, 28), (146, 30), (120, 28)] {
        resize(&mut model, cols, rows);
        assert_eq!(model.history_len(), 0, "the alternate screen");
        assert_no_waste(before, cols, rows, &format!("open, {cols} columns"));
    }
    model.feed(b"\x1b[?1049l");
    assert_eq!(model.history_len(), SCROLLBACK);
    assert_no_waste(before, 120, 28, "closed");
}

/// What a server sends for the clipboard, up to a limit of one mebibyte for each text.
#[test]
fn copied_text_does_not_pile_up() {
    const LIMIT: isize = 1024 * 1024;
    let mebibyte = "QUFB".repeat(LIMIT as usize / 4);
    let rows = [
        // The text and the end, how often, and how much stays.
        ("one that never ends", "", 100, LIMIT / 100),
        (
            "a new one for each that has no end",
            "\x1b]52;c;",
            20,
            LIMIT,
        ),
        ("whole texts", "\x07\x1b]52;c;", 20, LIMIT),
    ];
    for (what, end, times, stays) in rows {
        let mut model = TerminalModel::new(GridSize::new(80, 24), 0, true);
        model.feed(b"\x1b]52;c;");
        let before = LIVE.get();
        PEAK.set(before);
        for _ in 0..times {
            model.feed(mebibyte.as_bytes());
            model.feed(end.as_bytes());
        }
        let live = LIVE.get() - before;
        assert!(live <= stays, "{what}: {live} bytes stay");
        // The last text, the next one, and its copy while the buffer grows or is decoded.
        let peak = PEAK.get() - before;
        assert!(peak <= 3 * LIMIT, "{what}: {peak} bytes at once");
    }
    // The end of the connection.
    let mut model = TerminalModel::new(GridSize::new(80, 24), 0, true);
    let before = LIVE.get();
    model.feed(b"\x1b]52;c;");
    model.feed(mebibyte.as_bytes());
    assert!(LIVE.get() - before >= LIMIT, "it is kept until then");
    model.feed(b"\x18");
    let live = LIVE.get() - before;
    assert!(live <= LIMIT / 100, "{live} bytes stay");
}
