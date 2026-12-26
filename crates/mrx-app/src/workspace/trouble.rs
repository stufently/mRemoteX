//! Something that a person has to do something about.

use gpui_kit::SharedString;

use crate::saver::NotSaved;
use crate::strings;

pub struct Trouble {
    pub reason: NotSaved,
    pub text: SharedString,
}

impl Trouble {
    pub(super) fn of_document(reason: NotSaved) -> Self {
        let text = strings::not_saved(&reason).into();
        Self { reason, text }
    }

    pub(super) fn of_keys(reason: NotSaved) -> Self {
        let text = strings::key_not_saved(&reason).into();
        Self { reason, text }
    }

    pub(super) fn of_new_secrets(reason: NotSaved) -> Self {
        let text = strings::no_new_secrets(&reason).into();
        Self { reason, text }
    }
}
