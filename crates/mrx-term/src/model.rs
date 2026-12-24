//! `TerminalModel`: server output, size and scrolling.

use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Grid, Scroll};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Config, MIN_COLUMNS, MIN_SCREEN_LINES, Osc52, TermMode};
use alacritty_terminal::vte::ansi::{Processor, Rgb as VteRgb, Timeout};

use crate::screen::{self, Screen};
use crate::stream::StreamFilter;

/// Most replies returned by one `feed`. No reply is longer than a few dozen
/// bytes, so this also limits the size. The rest is dropped.
const MAX_REPLIES: usize = 1024;

/// Size of the visible part, in cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GridSize {
    pub cols: u16,
    pub rows: u16,
}

impl GridSize {
    /// Raises the size to at least 2×1: a wide character needs two columns.
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            cols: cols.max(MIN_COLUMNS as u16),
            rows: rows.max(MIN_SCREEN_LINES as u16),
        }
    }
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.cols)
    }
}

/// Terminal modes that change how input is encoded.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct InputMode {
    pub app_cursor: bool,
    pub bracketed_paste: bool,
}

type ColorFormatter = Arc<dyn Fn(VteRgb) -> String + Sync + Send>;

enum Reply {
    Text(String),
    /// The color is looked up after parsing: the listener cannot reach `Term`.
    Color(usize, ColorFormatter),
}

/// What the terminal reported while parsing one chunk.
#[derive(Default)]
struct Events {
    replies: Vec<Reply>,
    /// `Some(None)` means the title was reset.
    title: Option<Option<String>>,
    #[cfg(test)]
    log: Vec<Event>,
}

#[derive(Clone, Default)]
struct Listener(Arc<Mutex<Events>>);

impl Listener {
    fn events(&self) -> MutexGuard<'_, Events> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let mut events = self.events();
        #[cfg(test)]
        events.log.push(event.clone());
        let reply = match event {
            Event::PtyWrite(text) => Reply::Text(text),
            Event::ColorRequest(index, format) => Reply::Color(index, format),
            Event::Title(title) => {
                events.title = Some(Some(title));
                return;
            }
            Event::ResetTitle => {
                events.title = Some(None);
                return;
            }
            _ => return,
        };
        if events.replies.len() < MAX_REPLIES {
            events.replies.push(reply);
        }
    }
}

/// Turns off buffering of synchronized updates. The parser would hold the output
/// back until the server ends the update, and the last bytes before a
/// disconnect could stay invisible.
#[derive(Default)]
struct NoSyncBuffering;

impl Timeout for NoSyncBuffering {
    fn set_timeout(&mut self, _: Duration) {}

    fn clear_timeout(&mut self) {}

    fn pending_timeout(&self) -> bool {
        false
    }
}

/// What resizes have left in memory.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Unused {
    #[default]
    Nothing,
    /// Lines in reserve.
    Lines,
    /// Also room for more cells in the rows, after another width.
    LinesAndCells,
}

/// A terminal without a window: takes server output, gives screen snapshots.
pub struct TerminalModel {
    term: Term<Listener>,
    parser: Processor<NoSyncBuffering>,
    filter: StreamFilter,
    listener: Listener,
    title: Option<String>,
    size: GridSize,
    unused: Unused,
}

impl TerminalModel {
    /// `scrollback` is the number of lines kept above the visible part.
    pub fn new(size: GridSize, scrollback: usize) -> Self {
        let size = GridSize::new(size.cols, size.rows);
        let config = Config {
            scrolling_history: scrollback,
            // The server must not read or replace the local clipboard.
            osc52: Osc52::Disabled,
            ..Config::default()
        };
        let listener = Listener::default();
        Self {
            term: Term::new(config, &size, listener.clone()),
            parser: Processor::new(),
            filter: StreamFilter::new(),
            listener,
            title: None,
            size,
            unused: Unused::default(),
        }
    }

    /// Parses server output. Returns the bytes to send back to the server.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        let Self {
            term,
            parser,
            filter,
            ..
        } = self;
        let grid = (term.columns(), term.screen_lines());
        filter.push(bytes, grid, |piece| parser.advance(term, piece));
        // Scrolling a region while the view is scrolled back can move the view
        // above the oldest line, where the grid panics. This clamps it again.
        if term.grid().display_offset() > term.grid().history_size() {
            term.scroll_display(Scroll::Delta(0));
        }

        let mut events = self.listener.events();
        if let Some(title) = events.title.take() {
            self.title = title;
        }
        let mut output = Vec::new();
        for reply in events.replies.drain(..) {
            let text = match reply {
                Reply::Text(text) => text,
                Reply::Color(index, format) => {
                    let color = screen::indexed_color(self.term.colors(), index);
                    format(VteRgb {
                        r: color.0,
                        g: color.1,
                        b: color.2,
                    })
                }
            };
            output.extend_from_slice(text.as_bytes());
        }
        output
    }

    pub fn resize(&mut self, size: GridSize) {
        let size = GridSize::new(size.cols, size.rows);
        let unused = match (self.size.cols == size.cols, self.size.rows == size.rows) {
            (true, true) => return,
            (true, false) => Unused::Lines,
            (false, _) => Unused::LinesAndCells,
        };
        self.unused = self.unused.max(unused);
        self.size = size;
        self.term.resize(size);
    }

    /// Frees the memory that `resize` leaves behind: the history can take twice as
    /// much after one more column. Call it when the size stays: it takes longer than
    /// the resize itself. `false` means that there was nothing to free.
    ///
    /// `Term` gives access only to the visible screen, so this switches to the other
    /// one and back. What the switch changes is put aside.
    pub fn free_unused(&mut self) -> bool {
        let new_width = match mem::take(&mut self.unused) {
            Unused::Nothing => return false,
            Unused::Lines => false,
            Unused::LinesAndCells => true,
        };
        let term = &mut self.term;
        let selection = term.selection.take();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            let mut alternate = mem::replace(term.grid_mut(), Grid::new(1, 1, 0));
            free_unused(&mut alternate, new_width);
            term.swap_alt();
            free_unused(term.grid_mut(), new_width);
            // The main screen saves its cursor here, as when a program opens the
            // alternate one.
            term.swap_alt();
            *term.grid_mut() = alternate;
        } else {
            free_unused(term.grid_mut(), new_width);
            let saved_cursor = term.grid().saved_cursor.clone();
            // Clears the alternate screen. A program that opens it does the same.
            term.swap_alt();
            free_unused(term.grid_mut(), new_width);
            term.swap_alt();
            term.grid_mut().saved_cursor = saved_cursor;
        }
        term.selection = selection;
        true
    }

    pub fn size(&self) -> GridSize {
        self.size
    }

    /// Moves the view: a positive `delta` shows older lines.
    pub fn scroll_lines(&mut self, delta: i32) {
        // The grid adds `delta` to its offset without an overflow check.
        let limit = i32::try_from(self.history_len()).unwrap_or(i32::MAX / 2);
        self.term
            .scroll_display(Scroll::Delta(delta.clamp(-limit, limit)));
    }

    /// Number of lines above the visible part.
    pub fn history_len(&self) -> usize {
        self.term.grid().history_size()
    }

    /// Window title set by the server.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn input_mode(&self) -> InputMode {
        let mode = self.term.mode();
        InputMode {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
        }
    }

    /// Snapshot of the visible part for drawing.
    pub fn screen(&self) -> Screen {
        screen::snapshot(&self.term, self.size)
    }
}

fn free_unused(grid: &mut Grid<Cell>, new_width: bool) {
    // More height can add a thousand lines in reserve, also to the alternate screen.
    grid.truncate();
    if new_width {
        // Longer and rewrapped rows have room for more cells than they need, shorter
        // ones for as many as before. A copy has none. Not row by row: every new row
        // would take the place of an old one that is almost twice as long, and the
        // system would get nothing back.
        *grid = grid.clone();
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::index::{Column, Line, Point, Side};
    use alacritty_terminal::selection::{Selection, SelectionType};

    use super::*;

    fn assert_same(freed: &TerminalModel, bare: &TerminalModel, case: &str) {
        let (a, b) = (freed.term.grid(), bare.term.grid());
        assert_eq!(a.total_lines(), b.total_lines(), "{case}");
        for line in a.topmost_line().0..=a.bottommost_line().0 {
            assert!(a[Line(line)] == b[Line(line)], "{case}: line {line}");
        }
        assert_eq!(a.cursor, b.cursor, "{case}");
        assert_eq!(a.saved_cursor, b.saved_cursor, "{case}");
        assert_eq!(a.display_offset(), b.display_offset(), "{case}");
        assert_eq!(freed.term.mode(), bare.term.mode(), "{case}");
        assert_eq!(freed.term.selection, bare.term.selection, "{case}");
        assert!(freed.screen() == bare.screen(), "{case}");
    }

    #[test]
    fn freeing_memory_after_a_resize_changes_nothing_else() {
        let start = GridSize::new(40, 10);
        let mut text = String::new();
        for i in 0..150 {
            text += &format!("\x1b[3{}m{i} {}漢e\u{301}\r\n", i % 8, "ab ".repeat(i % 40));
        }
        // The cursor is in a line that wraps.
        text += &"x".repeat(55);
        let vim = "\x1b[?1049h\x1b[H\x1b[44mvim\x1b[5;7H\x1b7\x1b[3;4Hy";
        for alternate in [false, true] {
            for scroll in [0, 30] {
                for (cols, rows) in [(41, 10), (90, 10), (23, 10), (40, 17), (40, 4), (55, 6)] {
                    let case = format!("{alternate} {scroll} {cols}x{rows}");
                    let mut models = [(); 2].map(|()| TerminalModel::new(start, 200));
                    for model in &mut models {
                        model.feed(text.as_bytes());
                        model.scroll_lines(scroll);
                        if alternate {
                            model.feed(vim.as_bytes());
                        }
                        let point = Point::new(Line(2), Column(1));
                        let mut selection =
                            Selection::new(SelectionType::Simple, point, Side::Left);
                        selection.update(Point::new(Line(3), Column(5)), Side::Right);
                        model.term.selection = Some(selection);
                    }
                    let [freed, bare] = &mut models;
                    for size in [GridSize::new(cols, rows), start] {
                        freed.resize(size);
                        assert!(freed.free_unused());
                        assert!(!freed.free_unused(), "{case}: only once");
                        bare.resize(size);
                        assert_same(freed, bare, &case);
                    }
                    for more in ["\x1b8z\r\n", "\x1b[?1049l", "more\r\nlines\r\n"] {
                        freed.feed(more.as_bytes());
                        bare.feed(more.as_bytes());
                        assert_same(freed, bare, &case);
                    }
                }
            }
        }
    }

    #[test]
    fn ordinary_repeats_look_as_the_parser_makes_them() {
        let size = GridSize::new(20, 4);
        let bare = |output: &[u8]| {
            let mut model = TerminalModel::new(size, 100);
            model.parser.advance(&mut model.term, output);
            model.screen()
        };
        // Up to a full line, then a full screen and some unusual ways to write it.
        let mut repeats: Vec<_> = (0..=20).map(|n| format!("\x1b[{n}b")).collect();
        let unusual = [
            "", "80", "007", "7;90", "7:90", ";90", "1\n2", "1\x7f2", "?90", "90 ",
        ];
        repeats.extend(unusual.map(|n| format!("\x1b[{n}b")));
        for repeat in repeats {
            for text in ["a", "漢", "e\u{301}x"] {
                let output = format!("old\r\n12345{text}{repeat}\x1b[31mz").into_bytes();
                let expected = bare(&output);
                for split in 0..=output.len() {
                    let mut model = TerminalModel::new(size, 100);
                    model.feed(&output[..split]);
                    model.feed(&output[split..]);
                    let same = model.screen() == expected;
                    assert!(same, "{text} {repeat:?} split at {split}");
                }
            }
        }
    }

    #[test]
    fn long_way_back_over_tab_stops_is_cut_to_the_line() {
        let size = GridSize::new(20, 2);
        for stops in ["", "\x1b[3g", "\x1b[3g\x1b[6G\x1bH\x1b[13G\x1bH"] {
            for back in [
                "", "0", "1", "2", "19", "20", "21", "65535", "99999;1", "1;99",
            ] {
                let output = format!("{stops}\x1b[18G\x1b[{back}Zx").into_bytes();
                let mut bare = TerminalModel::new(size, 100);
                bare.parser.advance(&mut bare.term, &output);
                for split in 0..=output.len() {
                    let mut model = TerminalModel::new(size, 100);
                    model.feed(&output[..split]);
                    model.feed(&output[split..]);
                    let same = model.screen() == bare.screen();
                    assert!(same, "{stops:?} {back:?} split at {split}");
                }
            }
        }

        let mut passed = Vec::new();
        let grid = (20, 2);
        StreamFilter::new().push(b"\x1b[65535Z\x1b[20Z", grid, |piece| {
            passed.extend_from_slice(piece);
        });
        // The new sequence takes the place of the one that is not finished.
        assert_eq!(passed, b"\x1b[65535\x1b[20Z\x1b[20Z");
    }

    fn marks(model: &TerminalModel) -> usize {
        let cells = model.term.grid().display_iter();
        cells
            .filter_map(|cell| cell.zerowidth().map(<[char]>::len))
            .sum()
    }

    #[test]
    fn combining_marks_are_not_repeated() {
        for between in [
            "",
            "\r",
            "\x1b[31m",
            "\x1b[?25h",
            "\x1b[2 q",
            "\x1b[H",
            "\x1b(B",
            "\x1b7",
            "\x1b]2;title\x07",
            "\x1bPtext\x1b\\",
            "\x1b[65535b",
        ] {
            let output = format!("e\u{301}{between}\x1b[50b").into_bytes();
            for split in 0..=output.len() {
                let mut model = TerminalModel::new(GridSize::new(80, 24), 100);
                model.feed(&output[..split]);
                model.feed(&output[split..]);
                assert_eq!(marks(&model), 1, "{between:?} split at {split}");
            }
        }
    }

    #[test]
    fn combining_marks_in_text_are_kept() {
        let mut model = TerminalModel::new(GridSize::new(80, 24), 100);
        model.feed(format!("e{}", "\u{301}".repeat(100)).as_bytes());
        assert_eq!(marks(&model), 100);
    }

    #[test]
    fn osc52_emits_no_clipboard_events() {
        let mut model = TerminalModel::new(GridSize::new(80, 24), 100);
        model.feed(b"\x1b]52;c;aGk=\x07");
        model.feed(b"\x1b]52;c;?\x07");
        // Proves that the log works.
        model.feed(b"\x07");

        let events = model.listener.events();
        assert!(events.log.iter().any(|e| matches!(e, Event::Bell)));
        assert!(
            !events
                .log
                .iter()
                .any(|e| matches!(e, Event::ClipboardStore(..) | Event::ClipboardLoad(..)))
        );
    }
}
