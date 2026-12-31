//! `TerminalModel`: server output, size and scrolling.

mod events;
mod mode;
mod output;
mod unused;

use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::{Config, MIN_COLUMNS, MIN_SCREEN_LINES, Osc52};
use alacritty_terminal::vte::ansi::{Processor, Rgb as VteRgb};
use mrx_agent::program::ProgramEvent;

use crate::screen;
use crate::search::Searching;
use crate::selection::FirstWord;
use crate::stream::{Copied, Offers, Programs, StreamFilter};
use events::{Listener, NoSyncBuffering, Reply};
pub use mode::InputMode;
use output::Output;
use unused::Unused;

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

/// A terminal without a window: takes server output, gives screen snapshots.
pub struct TerminalModel {
    pub(crate) term: Term<Listener>,
    pub(crate) first_word: Option<FirstWord>,
    pub(crate) searching: Searching,
    parser: Processor<NoSyncBuffering>,
    filter: StreamFilter,
    listener: Listener,
    title: Option<String>,
    size: GridSize,
    unused: Unused,
}

impl TerminalModel {
    /// `scrollback` is the number of lines kept above the visible part.
    pub fn new(size: GridSize, scrollback: usize, offers: Offers) -> Self {
        let size = GridSize::new(size.cols, size.rows);
        let config = Config {
            scrolling_history: scrollback,
            // The library must neither answer with the clipboard nor replace it.
            osc52: Osc52::Disabled,
            ..Config::default()
        };
        let listener = Listener::default();
        Self {
            term: Term::new(config, &size, listener.clone()),
            first_word: None,
            searching: Searching::default(),
            parser: Processor::new(),
            filter: StreamFilter::new(offers),
            listener,
            title: None,
            size,
            unused: Unused::default(),
        }
    }

    /// Parses server output. Returns the bytes to send back to the server.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.searching.lines_change();
        let Self {
            term,
            parser,
            filter,
            listener,
            ..
        } = self;
        let grid = (term.columns(), term.screen_lines());
        let mut output = Output {
            term,
            parser,
            listener,
        };
        filter.push(bytes, grid, &mut output);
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

    /// The last text for the clipboard since the last call.
    pub fn take_copied(&mut self) -> Option<Copied> {
        self.filter.take_copied()
    }

    /// What programs have said about themselves since the last call, the oldest first. Of too much
    /// only the newest is there.
    pub fn take_programs(&mut self) -> Vec<ProgramEvent> {
        self.filter.take_programs()
    }

    /// The terminal is for something else from now on, such as a session of tmux.
    pub fn set_programs(&mut self, programs: Programs) {
        self.filter.set_programs(programs);
    }

    pub fn resize(&mut self, size: GridSize) {
        let size = GridSize::new(size.cols, size.rows);
        let unused = match (self.size.cols == size.cols, self.size.rows == size.rows) {
            (true, true) => return,
            (true, false) => Unused::Lines,
            (false, _) => Unused::LinesAndCells,
        };
        self.unused = self.unused.max(unused);
        self.searching.lines_change();
        self.size = size;
        // The library can move a selection to another line if its own line goes.
        self.clear_selection();
        self.term.resize(size);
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

    /// Another session begins, and the title is of the last one.
    pub fn forget_title(&mut self) {
        self.title = None;
    }
}

#[cfg(test)]
mod tests;
