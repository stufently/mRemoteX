//! Links that programs set: OSC 8.
//!
//! The parser leaves control characters out of the address, loses what comes after its sixteenth
//! part, and takes a sequence that was cut off for a whole one. Each makes another address that
//! looks like a good one. So the whole sequence is looked at before the parser gets it.

use super::MAX_OSC_LEN;

/// How the sequence begins, without what begins every OSC.
pub(super) const START: &[u8] = b"8;";

/// What ends the link before it: no parameters and no address.
pub(super) const NO_LINK: &str = ";";

/// Most `;` in an address. The parser takes them for the ends of parts.
const MAX_SEPARATORS: usize = 12;

/// The part of the sequence that has arrived, after `START`.
#[derive(Default)]
pub(super) struct Osc8 {
    rest: Vec<u8>,
    is_too_long: bool,
}

impl Osc8 {
    pub(super) fn begin(&mut self) {
        *self = Self::default();
    }

    pub(super) fn push(&mut self, byte: u8) {
        if START.len() + self.rest.len() < MAX_OSC_LEN {
            self.rest.push(byte);
        } else {
            self.is_too_long = true;
        }
    }

    /// What the parser may have after `START`.
    pub(super) fn finish(&mut self) -> String {
        let Self { rest, is_too_long } = std::mem::take(self);
        let rest = String::from_utf8(rest).ok();
        rest.filter(|rest| !is_too_long && is_whole(rest))
            .unwrap_or_else(|| NO_LINK.to_owned())
    }
}

fn is_whole(rest: &str) -> bool {
    !rest.contains(char::is_control)
        && rest
            .split_once(';')
            .is_some_and(|(_, address)| address.matches(';').count() <= MAX_SEPARATORS)
}
