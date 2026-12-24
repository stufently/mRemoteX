//! Prepares raw server output for the parser.
//!
//! This is not a parser. It works around three properties of vte 0.15:
//!
//! - after a character split between two calls, vte can lose the character that
//!   follows it, so the parser must only see complete characters;
//! - vte collects an OSC string of any length in memory;
//! - vte runs REP ("repeat the last character", `CSI n b`) up to 65535 times,
//!   so 64 KB of output could hold the terminal for seconds.

/// Longest OSC string (title, hyperlink, colors) passed on, in bytes.
pub(crate) const MAX_OSC_LEN: usize = 4096;

/// vte ignores a control sequence with this many separators between parameters.
const MAX_SEPARATORS: usize = 32;

/// Aborts the sequence that the parser is in and does nothing else.
const CAN: &[u8] = b"\x18";

/// What the parser gets.
pub(crate) enum Piece<'a> {
    Bytes(&'a [u8]),
    /// A REP sequence taken out of the output.
    Repeat {
        count: usize,
        /// Repeats of the same character right before this one.
        done: usize,
    },
}

/// Where the parser is, as far as the limits need to know.
#[derive(Clone, Copy)]
enum State {
    Other,
    Escape,
    /// Inside a control sequence without private markers and intermediates.
    Csi {
        /// The first parameter so far.
        count: u16,
        separators: usize,
    },
    /// Inside an OSC string that already has this many bytes.
    Osc(usize),
}

pub(crate) struct StreamFilter {
    state: State,
    /// Length of the current run of REP sequences with nothing between them.
    repeated: usize,
    /// Start of a character whose end has not arrived yet.
    partial: [u8; 4],
    partial_len: usize,
}

impl StreamFilter {
    pub(crate) fn new() -> Self {
        Self {
            state: State::Other,
            repeated: 0,
            partial: [0; 4],
            partial_len: 0,
        }
    }

    /// Passes `bytes` to `emit` in pieces that never end inside a character.
    pub(crate) fn push(&mut self, mut bytes: &[u8], mut emit: impl FnMut(Piece)) {
        // The size of the grid may have changed since the last call.
        self.repeated = 0;
        while self.partial_len > 0 {
            let Some((&byte, rest)) = bytes.split_first() else {
                return;
            };
            self.partial[self.partial_len] = byte;
            let candidate = self.partial;
            let candidate = &candidate[..=self.partial_len];
            match std::str::from_utf8(candidate) {
                Ok(_) => {
                    self.partial_len = 0;
                    bytes = rest;
                    self.limit(candidate, &mut emit);
                }
                Err(error) if error.error_len().is_none() => {
                    self.partial_len += 1;
                    bytes = rest;
                }
                Err(_) => {
                    // The character will never be complete. `byte` starts something new.
                    self.partial_len = 0;
                    self.limit("\u{fffd}".as_bytes(), &mut emit);
                }
            }
        }

        let (complete, partial) = bytes.split_at(bytes.len() - partial_suffix_len(bytes));
        self.limit(complete, &mut emit);
        self.partial[..partial.len()].copy_from_slice(partial);
        self.partial_len = partial.len();
    }

    /// Passes everything on, except the part of an OSC string above the limit.
    /// REP sequences go separately.
    fn limit(&mut self, bytes: &[u8], emit: &mut impl FnMut(Piece)) {
        let mut start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            self.state = match (self.state, byte) {
                (_, 0x1b) => State::Escape,
                (State::Other, _) | (_, 0x18 | 0x1a) => State::Other,
                (State::Escape, b']') => State::Osc(0),
                (State::Escape, b'[') => State::Csi {
                    count: 0,
                    separators: 0,
                },
                (
                    State::Csi {
                        count,
                        separators: 0,
                    },
                    b'0'..=b'9',
                ) => State::Csi {
                    count: count
                        .saturating_mul(10)
                        .saturating_add((byte - b'0').into()),
                    separators: 0,
                },
                (state @ State::Csi { .. }, b'0'..=b'9') => state,
                (State::Csi { count, separators }, b':' | b';') => State::Csi {
                    count,
                    separators: separators + 1,
                },
                (State::Csi { count, separators }, b'b') if separators < MAX_SEPARATORS => {
                    // The parser has seen the sequence up to here.
                    if start < i {
                        emit(Piece::Bytes(&bytes[start..i]));
                    }
                    emit(Piece::Bytes(CAN));
                    start = i + 1;
                    let count = usize::from(count.max(1));
                    emit(Piece::Repeat {
                        count,
                        done: self.repeated,
                    });
                    self.repeated = self.repeated.saturating_add(count);
                    self.state = State::Other;
                    continue;
                }
                (State::Csi { .. }, b' '..=b'~') => State::Other,
                // vte executes control characters here and stays in the sequence.
                (state @ (State::Escape | State::Csi { .. }), 0x00..=0x1f | 0x7f..) => {
                    self.repeated = 0;
                    state
                }
                (State::Escape, _) | (State::Osc(_), 0x07) => State::Other,
                (State::Osc(len), _) if len < MAX_OSC_LEN => State::Osc(len + 1),
                (State::Osc(len), _) => {
                    if start < i {
                        emit(Piece::Bytes(&bytes[start..i]));
                    }
                    start = i + 1;
                    State::Osc(len)
                }
            };
            if matches!(self.state, State::Other | State::Osc(_)) {
                self.repeated = 0;
            }
        }
        if start < bytes.len() {
            emit(Piece::Bytes(&bytes[start..]));
        }
    }
}

/// Length of an unfinished but so far valid character at the end of `bytes`.
fn partial_suffix_len(bytes: &[u8]) -> usize {
    for len in 1..=bytes.len().min(3) {
        let suffix = &bytes[bytes.len() - len..];
        // Go back over continuation bytes to the byte that starts the character.
        if suffix[0] & 0b1100_0000 == 0b1000_0000 {
            continue;
        }
        return match std::str::from_utf8(suffix) {
            Err(error) if error.valid_up_to() == 0 && error.error_len().is_none() => len,
            _ => 0,
        };
    }
    0
}
