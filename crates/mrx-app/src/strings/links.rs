//! Links in a terminal.

use mrx_term::Doubt;

use crate::terminal_view::LinkClick;

pub const OPEN_LINK: &str = "Open link";
pub const OPEN_LINK_TITLE: &str = "Open this link?";
pub const LINK_COPIED: &str = "Link copied";

/// What a click does, before the address in the status bar.
pub fn link_click(click: LinkClick) -> &'static str {
    match click {
        LinkClick::Open => "Click to open:",
        LinkClick::Copy => "Click to copy:",
    }
}

/// The address stands under it.
pub fn link_doubt(doubt: Doubt) -> &'static str {
    match doubt {
        Doubt::MayBeCut => {
            "The address may go on after the end of the link, so this may not be all of it:"
        }
        Doubt::OtherText => "The text of the link looks like another address. It leads to:",
        Doubt::Joined => {
            "The address was put together from several lines, and some of them may not belong to it:"
        }
        Doubt::NoScheme => "The text has no https:// and may be no web address. It would lead to:",
    }
}

pub fn doubtful_link_copied(doubt: Doubt) -> &'static str {
    match doubt {
        Doubt::MayBeCut => "Link copied. It may not be the whole address.",
        Doubt::OtherText => "Link copied. Its text looks like another address.",
        Doubt::Joined => "Link copied from several lines. Check that all of them belong to it.",
        Doubt::NoScheme => "Link copied with https:// before it.",
    }
}
