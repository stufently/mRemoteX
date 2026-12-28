//! What the terminal answers to the server by itself.

use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};

/// How many bytes of replies may wait for the server.
const MAX_REPLIES: usize = 64 * 1024;

/// Replies of the terminal to the server, bounded by bytes. A server that asks
/// without reading the answers loses them; reading its output never waits.
pub(super) struct Replies {
    queue: mpsc::UnboundedSender<Reply>,
    room: Arc<Semaphore>,
}

pub(super) struct Reply {
    pub(super) bytes: Vec<u8>,
    /// Given back when the reply is written.
    _room: OwnedSemaphorePermit,
}

pub(super) fn reply_queue() -> (Replies, mpsc::UnboundedReceiver<Reply>) {
    let (queue, waiting) = mpsc::unbounded_channel();
    let room = Arc::new(Semaphore::new(MAX_REPLIES));
    (Replies { queue, room }, waiting)
}

impl Replies {
    /// Takes the whole reply or nothing: half an escape sequence is garbage.
    pub(super) fn offer(&self, bytes: Vec<u8>) {
        if bytes.is_empty() || bytes.len() > MAX_REPLIES {
            return;
        }
        let room = self.room.clone().try_acquire_many_owned(bytes.len() as u32);
        if let Ok(room) = room {
            let _ = self.queue.send(Reply { bytes, _room: room });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_bounded_by_bytes() {
        let (replies, mut waiting) = reply_queue();
        replies.offer(Vec::new());
        replies.offer(vec![0; MAX_REPLIES + 1]);
        assert!(waiting.try_recv().is_err());

        replies.offer(vec![1; MAX_REPLIES - 1]);
        replies.offer(vec![2; 2]);
        replies.offer(vec![3; 1]);
        let first = waiting.try_recv().unwrap();
        assert_eq!(first.bytes[0], 1);
        assert_eq!(waiting.try_recv().unwrap().bytes, [3]);
        assert!(waiting.try_recv().is_err());

        // Still being written, so there is no room yet.
        replies.offer(vec![4; MAX_REPLIES - 1]);
        assert!(waiting.try_recv().is_err());
        drop(first);
        replies.offer(vec![5; MAX_REPLIES - 1]);
        assert_eq!(waiting.try_recv().unwrap().bytes[0], 5);
    }
}
