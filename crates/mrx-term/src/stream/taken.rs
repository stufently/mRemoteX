//! OSC strings that the parser does not get. It has their beginning and their end, which mean
//! nothing to it.

use super::messages::Form;
use super::{Parsed, StreamFilter, osc8};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Taken {
    /// Text for the clipboard.
    Copy,
    /// What a program says about itself.
    Report,
    /// Where a prompt or a command begins or ends.
    Mark,
    /// A link. The parser gets it at the end, if it is whole.
    Link,
    /// What a program tells the person at the terminal.
    Message(Form),
}

const ESC: u8 = 0x1b;

const STARTS: [(&[u8], Taken); 6] = [
    (b"52;", Taken::Copy),
    (b"7501;", Taken::Report),
    (b"133;", Taken::Mark),
    (osc8::START, Taken::Link),
    (b"9;", Taken::Message(Form::Text)),
    (b"777;", Taken::Message(Form::Command)),
];

/// Which of `STARTS` an OSC string can still be: a bit for each.
#[derive(Clone, Copy)]
pub(super) struct Fits(u8);

impl Fits {
    pub(super) const NONE: Self = Self(0);

    fn only(self, fits: impl Fn(&[u8], Taken) -> bool) -> Self {
        let starts = STARTS.iter().enumerate();
        let bits = starts.map(|(bit, (start, taken))| u8::from(fits(start, *taken)) << bit);
        Self(self.0 & bits.sum::<u8>())
    }

    /// With this byte at this place.
    pub(super) fn after(self, place: usize, byte: u8) -> Self {
        match self.0 {
            0 => self,
            _ => self.only(|start, _| start.get(place) == Some(&byte)),
        }
    }

    pub(super) fn is_any(self) -> bool {
        self.0 != 0
    }

    /// It has begun, with so many bytes.
    pub(super) fn whole(self, len: usize) -> Option<Taken> {
        let mut starts = STARTS.iter().enumerate();
        let found = starts.find(|(bit, (start, _))| self.0 & (1 << bit) != 0 && start.len() == len);
        found.map(|(_, (_, taken))| *taken)
    }
}

impl StreamFilter {
    /// Those that somebody wants.
    pub(super) fn takes(&self) -> Fits {
        Fits(u8::MAX).only(|_, taken| match taken {
            Taken::Copy => self.osc52.is_on(),
            Taken::Report | Taken::Mark => self.reports.is_on(),
            Taken::Link => true,
            Taken::Message(_) => self.messages.is_on(),
        })
    }

    pub(super) fn begin(&mut self, taken: Taken) {
        match taken {
            Taken::Copy => self.osc52.begin(),
            Taken::Report => self.reports.begin_report(),
            Taken::Mark => self.reports.begin_mark(),
            Taken::Link => self.osc8.begin(),
            Taken::Message(form) => self.messages.begin(form),
        }
    }

    pub(super) fn keep(&mut self, taken: Taken, byte: u8) {
        match taken {
            Taken::Copy => self.osc52.push(byte),
            Taken::Report | Taken::Mark => self.reports.push(byte),
            Taken::Link => self.osc8.push(byte),
            Taken::Message(_) => self.messages.push(byte),
        }
    }

    /// The string is complete. `end` is what ends it. The parser has everything before it, so an
    /// answer has its place among the others.
    pub(super) fn finish(&mut self, taken: Taken, end: &[u8], output: &mut impl Parsed) {
        match taken {
            Taken::Copy => self.osc52.finish(),
            Taken::Report | Taken::Mark => {
                if let Some(answer) = self.reports.finish(end) {
                    output.reply(answer);
                }
            }
            Taken::Link => {
                let link = self.osc8.finish();
                self.pass_link(&link, end[0] == ESC, output);
            }
            Taken::Message(_) => self.messages.finish(),
        }
    }

    /// It was cut off. `after_esc`: by an ESC that did not end it.
    pub(super) fn forget(&mut self, taken: Taken, after_esc: bool, output: &mut impl Parsed) {
        match taken {
            Taken::Copy => self.osc52.forget(),
            Taken::Report | Taken::Mark => self.reports.forget(),
            Taken::Link => self.pass_link(osc8::NO_LINK, after_esc, output),
            Taken::Message(_) => self.messages.forget(),
        }
    }

    /// Begins the sequence again: the start alone, which the parser has, changes nothing. What ends
    /// it is still to come. An ESC of it can be there already, if the output was cut after it, so
    /// the parser gets another one: two of them are like one.
    fn pass_link(&mut self, link: &str, after_esc: bool, output: &mut impl Parsed) {
        let mut piece = b"\x1b]".to_vec();
        piece.extend_from_slice(osc8::START);
        piece.extend_from_slice(link.as_bytes());
        piece.extend(after_esc.then_some(ESC));
        self.pass(&piece, output);
    }
}
