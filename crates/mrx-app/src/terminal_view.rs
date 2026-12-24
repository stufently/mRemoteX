//! A terminal in the window: a bridge from the session, drawing and input.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use mrx_ssh::{SessionEvent, SessionSink};
use mrx_term::{GridSize, TerminalModel};
use parking_lot::Mutex;
use tokio::sync::mpsc;

/// A terminal that the session writes to and the window draws.
pub struct SharedTerminal {
    pub model: Mutex<TerminalModel>,
    /// The model has changed since the window last looked at it.
    pub dirty: AtomicBool,
}

impl SharedTerminal {
    pub fn new(model: TerminalModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            dirty: AtomicBool::new(false),
        })
    }
}

/// Parses the output of a session into a `SharedTerminal` and passes its events
/// to the window.
pub struct ViewSink {
    shared: Arc<SharedTerminal>,
    events: mpsc::UnboundedSender<SessionEvent>,
}

impl ViewSink {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new(shared: Arc<SharedTerminal>) -> (Self, mpsc::UnboundedReceiver<SessionEvent>) {
        let (events, receiver) = mpsc::unbounded_channel();
        (Self { shared, events }, receiver)
    }
}

impl SessionSink for ViewSink {
    fn on_output(&mut self, _bytes: &[u8]) -> Vec<u8> {
        Vec::new()
    }

    fn on_event(&mut self, _event: SessionEvent) {}
}

/// Number of whole cells that fit into the area.
pub fn grid_size(_width: f32, _height: f32, _cell_w: f32, _cell_h: f32) -> GridSize {
    GridSize::new(0, 0)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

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
}
