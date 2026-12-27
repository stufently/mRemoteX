//! Where the user is in the window.

use std::sync::Arc;

use gpui_kit::SharedString;
use mrx_core::ImportPlan;
use mrx_import::{ConfCons, Contents};

use super::keys::Keys;
use super::reading::Vault;

/// What the window knows about the file.
pub(super) enum Step {
    /// No file was read, or another one is named now.
    NoFile,
    /// Why this file cannot be used.
    Broken(SharedString),
    /// Without its password nothing of it can be shown.
    Locked(Arc<ConfCons>),
    Preview(Box<Preview>),
    /// Everything is in the tree. The report stays. The keys are only for mRemoteNG.
    Done(Option<Keys>),
}

pub(super) struct Preview {
    /// None while a thread reads its passwords.
    pub(super) contents: Option<Contents>,
    /// None: there are no passwords that could be read.
    pub(super) vault: Option<Vault>,
    /// What is on the screen. None: the tree refuses the list.
    pub(super) plan: Option<ImportPlan>,
    /// The passwords are in `contents`.
    pub(super) has_passwords: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Busy {
    File,
    Key,
    /// How many are done, out of how many.
    Passwords(usize, usize),
    /// The passwords in work are finished first.
    Stopping,
    Saving,
}
