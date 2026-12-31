//! Links in a terminal.

use mrx_term::Doubt;

pub const OPEN_LINK: &str = "Open link";
pub const OPEN_LINK_TITLE: &str = "Open this link?";

/// The address stands under it.
pub fn link_doubt(doubt: Doubt) -> &'static str {
    match doubt {
        Doubt::MayBeCut => {
            "The link ends where the program had no more space. This part of the address may not be \
             all of it:"
        }
        Doubt::OtherText => "The text of the link looks like another address. It leads to:",
    }
}
