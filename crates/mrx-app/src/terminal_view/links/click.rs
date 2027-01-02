//! What a click on a link does.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Modifiers, Window};
use mrx_term::Link;

use crate::clipboard;
use crate::open_address::{ask_first, open_address};
use crate::readable;
use crate::strings;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkClick {
    Open,
    Copy,
}

/// The notice after a copy. There is never more than one.
struct LinkCopied;

impl LinkClick {
    /// With Ctrl, and with Shift, too. AltGr is Ctrl and Alt.
    pub(super) fn with(modifiers: Modifiers) -> Option<Self> {
        let is_wanted = modifiers.control && !modifiers.alt && !modifiers.platform;
        is_wanted.then_some(if modifiers.shift {
            Self::Copy
        } else {
            Self::Open
        })
    }

    /// A copy does no harm, so a doubt is only told.
    pub(super) fn run(self, link: &Link, window: &mut Window, cx: &mut App) {
        let (address, doubt) = (link.address.clone(), link.doubt);
        match (self, doubt) {
            (Self::Open, None) => open_address(&address, cx),
            // The view is in use here, and the dialog has to look at the window.
            (Self::Open, Some(doubt)) => window.defer(cx, move |window, cx| {
                ask_first(address, doubt, window, cx);
            }),
            (Self::Copy, _) => {
                clipboard::copy(
                    address.as_str().to_owned(),
                    window,
                    cx,
                    move |window, cx| {
                        let notice = match doubt {
                            None => readable::success(strings::LINK_COPIED),
                            Some(doubt) => readable::info(strings::doubtful_link_copied(doubt)),
                        };
                        window.push_notification(notice.id::<LinkCopied>(), cx);
                    },
                );
            }
        }
    }
}
