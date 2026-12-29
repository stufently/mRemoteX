//! Text that the server wants on the clipboard: OSC 52.
//!
//! The parser would keep it in memory twice, takes a text that was cut off for a whole one, and
//! does not say that a text was too long. So the text does not get there.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// Most base64 for one text. Of a longer one nothing is kept.
const MAX_LEN: usize = 1024 * 1024;

/// What a server wants on the clipboard. There is no `Debug`: the text can be a secret.
pub enum Copied {
    Text(String),
    /// It was above the limit.
    TooLong,
}

/// The part of the sequence that has arrived.
enum Part {
    /// The names of the buffers. None means the clipboard.
    Buffers {
        is_empty: bool,
        has_clipboard: bool,
    },
    Text(Vec<u8>),
    TooLong,
    /// Not for the clipboard, or no sequence at all.
    Nothing,
}

pub(super) struct Osc52 {
    is_on: bool,
    part: Part,
    /// The last byte was an ESC, which ends the sequence only together with the next one.
    is_escaped: bool,
    /// Only the last one: nobody can use the others.
    copied: Option<Copied>,
}

impl Osc52 {
    pub(super) fn new(is_on: bool) -> Self {
        Self {
            is_on,
            part: Part::Nothing,
            is_escaped: false,
            copied: None,
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.is_on
    }

    pub(super) fn take(&mut self) -> Option<Copied> {
        self.copied.take()
    }

    pub(super) fn begin(&mut self) {
        self.part = Part::Buffers {
            is_empty: true,
            has_clipboard: false,
        };
    }

    pub(super) fn push(&mut self, byte: u8) {
        match &mut self.part {
            // The parser leaves them out of a string too.
            _ if byte < b' ' => {}
            Part::Buffers {
                is_empty,
                has_clipboard,
            } => match byte {
                b';' if *is_empty || *has_clipboard => self.part = Part::Text(Vec::new()),
                b';' => self.part = Part::Nothing,
                _ => {
                    *is_empty = false;
                    *has_clipboard |= byte == b'c';
                }
            },
            Part::Text(text) if text.len() == MAX_LEN => self.part = Part::TooLong,
            Part::Text(text) => text.push(byte),
            Part::TooLong | Part::Nothing => {}
        }
    }

    pub(super) fn escape(&mut self) {
        self.is_escaped = true;
    }

    /// Call it for every byte.
    pub(super) fn after_escape(&mut self, byte: u8) {
        if std::mem::take(&mut self.is_escaped) {
            match byte {
                b'\\' => self.finish(),
                _ => self.forget(),
            }
        }
    }

    /// The sequence is complete. A question for the content of the clipboard is no base64, so it
    /// is dropped like everything else that is broken.
    pub(super) fn finish(&mut self) {
        let copied = match std::mem::replace(&mut self.part, Part::Nothing) {
            Part::Text(text) => decode(&text).map(Copied::Text),
            Part::TooLong => Some(Copied::TooLong),
            Part::Buffers { .. } | Part::Nothing => None,
        };
        if copied.is_some() {
            self.copied = copied;
        }
    }

    pub(super) fn forget(&mut self) {
        self.part = Part::Nothing;
    }
}

/// None: broken or empty.
fn decode(text: &[u8]) -> Option<String> {
    let text = String::from_utf8(STANDARD.decode(text).ok()?).ok()?;
    (!text.is_empty()).then_some(text)
}
