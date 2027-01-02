//! Sessions without a server, for the tests.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mrx_core::{Command, NodeId};
use mrx_ssh::PtySize;

use super::*;
use crate::terminal_view::Remote;

/// Takes the place of a session and keeps what it gets.
#[derive(Clone, Default)]
pub struct Line {
    sent: Rc<RefCell<Vec<u8>>>,
    /// So often the program was told another size.
    pub resized: Rc<Cell<usize>>,
    pub closed: Rc<Cell<bool>>,
}

impl Remote for Line {
    fn send(&self, bytes: Vec<u8>) {
        self.sent.borrow_mut().extend(bytes);
    }

    fn resize(&self, _: PtySize) {
        self.resized.set(self.resized.get() + 1);
    }

    fn close(&self) {
        self.closed.set(true);
    }
}

impl Line {
    pub fn take(&self) -> String {
        String::from_utf8(self.sent.take()).unwrap()
    }
}

impl Fixture {
    /// A server of the tree on this computer, with the user "admin".
    pub fn here(
        &self,
        parent: Option<NodeId>,
        name: &str,
        port: u16,
        cx: &mut TestAppContext,
    ) -> NodeId {
        let id = self.server(parent, name, cx);
        let host = "127.0.0.1".to_owned();
        self.run(Command::SetHost { id, host }, cx);
        self.set(id, cx, |own| {
            (own.port, own.user) = (Some(port), Some("admin".into()));
        });
        id
    }

    /// The session of the tab goes, and this one gets its input.
    pub fn attach(&self, index: usize, cx: &mut TestAppContext) -> Line {
        self.update(cx, |main, _, cx| attach(main, index, cx))
    }

    /// Opens the server in a new tab. Its session cannot even say that it has failed.
    pub fn open_server(&self, id: NodeId, cx: &mut TestAppContext) -> Line {
        let line = self.update(cx, |main, window, cx| {
            main.open_server(id, window, cx);
            attach(main, main.tabs.len() - 1, cx)
        });
        self.frame(cx);
        line
    }

    pub fn event(&self, index: usize, event: SessionEvent, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| {
            let id = main.tabs.iter().nth(index).unwrap().id;
            main.on_session_event(id, Some(event), window, cx);
        });
        self.frame(cx);
    }

    /// The last line of the terminal.
    pub fn last_line(&self, index: usize, cx: &TestAppContext) -> String {
        self.main.read_with(cx, |main, _| {
            let lines = main.tabs.iter().nth(index).unwrap().lines();
            lines.last().cloned().unwrap_or_default()
        })
    }

    /// The middle of the tab, or another part of its width.
    pub fn tab_at(
        &self,
        index: usize,
        part: f32,
        cx: &mut TestAppContext,
    ) -> gpui_kit::Point<gpui_kit::Pixels> {
        self.frame(cx);
        self.main.read_with(cx, |main, _| {
            let tab = main.tab_scroll.bounds_for_item(index).unwrap();
            let x = tab.left() + main.tab_scroll.offset().x + tab.size.width * part;
            gpui_kit::point(x, tab.center().y)
        })
    }

    pub fn click_tab(&self, index: usize, cx: &mut TestAppContext) {
        let at = self.tab_at(index, 0.5, cx);
        let mut visual = gpui_kit::VisualTestContext::from_window(self.window, cx);
        visual.simulate_click(at, gpui_kit::Modifiers::none());
        self.frame(cx);
    }

    pub fn press_enter_later(&self, cx: &mut TestAppContext) {
        crate::double_click::let_time_pass();
        self.press("enter", cx);
        self.frame(cx);
    }

    pub fn tabs(&self, cx: &TestAppContext) -> usize {
        self.main.read_with(cx, |main, _| main.tabs.len())
    }

    /// The text next to the state of the tab: whether it waits, connects or is over.
    pub fn state(&self, index: usize, cx: &TestAppContext) -> &'static str {
        self.main.read_with(cx, |main, _| {
            match main.tabs.iter().nth(index).unwrap().state {
                TabState::Waiting => "waiting",
                TabState::Connecting => "connecting",
                TabState::Connected => "connected",
                TabState::Ended(_) => "ended",
            }
        })
    }

    pub fn problem(&self, cx: &TestAppContext) -> Option<String> {
        self.main.read_with(cx, |main, _| {
            let problem = main.problem.as_ref().or(main.address_problem.as_ref());
            problem.map(ToString::to_string)
        })
    }
}

fn attach(main: &mut MainWindow, index: usize, cx: &mut App) -> Line {
    let line = Line::default();
    let tab = main.tabs.iter_mut().nth(index).unwrap();
    // What the real session still says does not count.
    tab.events = None;
    tab.attach(Some(Rc::new(line.clone())), cx);
    line
}

/// Whether somebody has connected since the last time.
pub fn has_connection(server: &TcpListener) -> bool {
    // A connection of this computer is there at once, but the thread of the session is not.
    std::thread::sleep(Duration::from_millis(100));
    server.set_nonblocking(true).unwrap();
    let accepted = server.accept();
    server.set_nonblocking(false).unwrap();
    // Closing it would end the session.
    accepted
        .map(|(connection, _)| std::mem::forget(connection))
        .is_ok()
}
