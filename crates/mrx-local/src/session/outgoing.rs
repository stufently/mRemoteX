//! What the shell gets to read: keyboard input, and replies of the terminal.

use std::collections::VecDeque;

/// How many bytes of replies may wait for the shell.
const MAX_REPLIES: usize = 64 * 1024;

/// Input goes before replies. What has begun is written to its end.
#[derive(Default)]
pub(super) struct Outgoing {
    current: Vec<u8>,
    written: usize,
    input: VecDeque<Vec<u8>>,
    replies: VecDeque<Vec<u8>>,
    /// All bytes in `replies`.
    waiting: usize,
}

impl Outgoing {
    pub(super) fn input(&mut self, input: VecDeque<Vec<u8>>) {
        self.input.extend(input);
    }

    /// Takes the whole reply or nothing: half an escape sequence is garbage. A program
    /// that asks without reading the answers loses them.
    pub(super) fn reply(&mut self, bytes: Vec<u8>) {
        if !bytes.is_empty() && self.waiting + bytes.len() <= MAX_REPLIES {
            self.waiting += bytes.len();
            self.replies.push_back(bytes);
        }
    }

    /// The next bytes to write. Empty if there are none.
    pub(super) fn next(&mut self) -> &[u8] {
        while self.written == self.current.len() {
            self.written = 0;
            self.current = Vec::new();
            if let Some(input) = self.input.pop_front() {
                self.current = input;
            } else if let Some(reply) = self.replies.pop_front() {
                self.waiting -= reply.len();
                self.current = reply;
            } else {
                break;
            }
        }
        &self.current[self.written..]
    }

    /// Notes that so many of the next bytes are written.
    pub(super) fn wrote(&mut self, bytes: usize) {
        self.written += bytes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_goes_first_and_nothing_is_cut() {
        let mut outgoing = Outgoing::default();
        assert!(outgoing.next().is_empty());
        outgoing.reply(b"one".to_vec());
        outgoing.reply(b"two".to_vec());
        assert_eq!(outgoing.next(), b"one");
        outgoing.wrote(1);
        outgoing.input([b"".to_vec(), b"input".to_vec()].into());
        assert_eq!(outgoing.next(), b"ne");
        outgoing.wrote(2);
        assert_eq!(outgoing.next(), b"input");
        outgoing.wrote(5);
        assert_eq!(outgoing.next(), b"two");
        outgoing.wrote(3);
        assert!(outgoing.next().is_empty());
    }

    #[test]
    fn replies_are_bounded_by_bytes() {
        let mut outgoing = Outgoing::default();
        outgoing.reply(vec![0; MAX_REPLIES + 1]);
        assert!(outgoing.next().is_empty());
        outgoing.reply(vec![1; MAX_REPLIES - 1]);
        outgoing.reply(vec![2; 2]);
        outgoing.reply(vec![3; 1]);
        assert_eq!(outgoing.next().len(), MAX_REPLIES - 1);
        outgoing.wrote(MAX_REPLIES - 1);
        assert_eq!(outgoing.next(), [3]);
        outgoing.wrote(1);
        outgoing.reply(vec![4; MAX_REPLIES]);
        assert_eq!(outgoing.next().len(), MAX_REPLIES);
    }
}
