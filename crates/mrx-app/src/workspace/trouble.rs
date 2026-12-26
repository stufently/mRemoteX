//! Something that a person has to do something about.

use gpui_kit::SharedString;

use crate::double_click::Shown;
use crate::saver::NotSaved;
use crate::strings;

pub struct Trouble {
    pub reason: NotSaved,
    pub text: SharedString,
    pub shown: Shown,
}

impl Trouble {
    fn new(reason: NotSaved, text: SharedString) -> Self {
        let shown = Shown::now();
        Self {
            reason,
            text,
            shown,
        }
    }

    pub(super) fn of_document(reason: NotSaved) -> Self {
        let text = strings::not_saved(&reason).into();
        Self::new(reason, text)
    }

    pub(super) fn of_keys(reason: NotSaved) -> Self {
        let text = strings::key_not_saved(&reason).into();
        Self::new(reason, text)
    }

    pub(super) fn of_master(reason: NotSaved) -> Self {
        let text = strings::master_not_changed(&reason).into();
        Self::new(reason, text)
    }

    pub(super) fn of_new_secrets(reason: NotSaved) -> Self {
        let text = strings::no_new_secrets(&reason).into();
        Self::new(reason, text)
    }
}
