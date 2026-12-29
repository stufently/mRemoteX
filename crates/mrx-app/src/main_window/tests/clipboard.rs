//! Servers that want to copy text to the clipboard.

mod answers;
mod logins;
mod looking;
mod pressing;
mod waiting;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use mrx_core::{Account, NodeId};

use super::line::Line;
use super::*;
use crate::clipboard::tests::HeldClipboard;
use crate::terminal_view::COPY_PAUSE;

const ALLOW: &str = "clipboard-allow";
const NOT_NOW: &str = "clipboard-not-now";
const NEVER: &str = "clipboard-never";

/// As tmux writes it.
pub fn sequence(text: &str) -> String {
    format!("\x1b]52;;{}\x07", STANDARD.encode(text))
}

impl Fixture {
    /// The server of this tab copies the text, and the window has time to see it.
    pub fn copies(&self, index: usize, text: &str, cx: &mut TestAppContext) {
        self.sends(index, &sequence(text), cx);
        self.look(cx);
    }

    fn sends(&self, index: usize, output: &str, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| {
            main.tabs.iter().nth(index).unwrap().show(output)
        });
    }

    /// The next frame of the display, some time after the last text.
    fn look(&self, cx: &mut TestAppContext) {
        cx.executor().advance_clock(COPY_PAUSE);
        self.next_frame(cx);
        self.frame(cx);
    }

    fn next_frame(&self, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.simulate_next_frame(cx));
    }

    /// Whether the question is on the screen.
    fn wants_to_copy(&self, cx: &mut TestAppContext) -> bool {
        self.has("clipboard-question", cx)
    }

    /// What the file is going to have.
    fn saved_answers(&self, cx: &mut TestAppContext) -> Vec<(Account, bool)> {
        self.document(cx, |all| all.session.clipboard.clone())
    }
}

/// A clipboard that takes everything.
fn free_clipboard(cx: &mut TestAppContext) -> HeldClipboard {
    let clipboard = HeldClipboard::install(cx);
    clipboard.held.set(false);
    clipboard
}

fn copied(clipboard: &HeldClipboard) -> Vec<String> {
    clipboard.copied.take()
}

struct Stand {
    fixture: Fixture,
    clipboard: HeldClipboard,
    id: NodeId,
    line: Line,
    port: u16,
    _server: TcpListener,
}

/// The server "web-01" with a shell in its tab.
async fn stand(cx: &mut TestAppContext) -> Stand {
    let clipboard = free_clipboard(cx);
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let line = fixture.connected(id, cx);
    Stand {
        fixture,
        clipboard,
        id,
        line,
        port,
        _server: server,
    }
}

impl Fixture {
    /// A new tab of the server with its shell.
    fn connected(&self, id: NodeId, cx: &mut TestAppContext) -> Line {
        let line = self.open_server(id, cx);
        self.event(self.tabs(cx) - 1, SessionEvent::Connected, cx);
        line
    }
}
