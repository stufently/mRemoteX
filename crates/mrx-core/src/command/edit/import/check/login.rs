//! `own` and `expects` must tell the same story: what the node writes and what it is compared
//! with come from one file.

use super::super::super::can_be_saved;
use super::super::login::not_empty;
use crate::command::CommandError;
use crate::import::{Expect, ExpectedLogin, ExpectedPassword, ImportNode};
use crate::tree::NodeKind;

pub(super) fn check(node: &ImportNode) -> Result<(), CommandError> {
    // The id of a saved secret would be the one of another node.
    if node.own.secrets().next().is_some() {
        return Err(CommandError::UnknownSecret);
    }
    if node.password.as_ref().is_some_and(|it| !can_be_saved(it)) {
        return Err(CommandError::BadPassword);
    }
    if node.own.port == Some(0) {
        return Err(CommandError::BadPort);
    }
    let Some(expects) = &node.expects else {
        return match node.kind {
            NodeKind::Folder => Ok(()),
            NodeKind::Server { .. } | NodeKind::Foreign { .. } => Err(CommandError::BadImport),
        };
    };
    if expects.port == Expect::Exactly(0) {
        return Err(CommandError::BadPort);
    }
    let is_good = port_fits(node, expects)
        && user_fits(node, expects)
        && command_fits(node, expects)
        && password_fits(node, expects);
    is_good.then_some(()).ok_or(CommandError::BadImport)
}

/// No folder of the tree may choose the port.
fn port_fits(node: &ImportNode, expects: &ExpectedLogin) -> bool {
    match expects.port {
        Expect::Exactly(port) => node.own.port.is_none_or(|own| own == port),
        Expect::FromFolder => false,
    }
}

fn user_fits(node: &ImportNode, expects: &ExpectedLogin) -> bool {
    let own = &node.own.user;
    match &expects.user {
        Expect::Exactly(user) => own.is_none() || not_empty(own) == not_empty(user),
        // A password of its own or of a folder would go out under a name that somebody
        // gives to a folder in between.
        Expect::FromFolder => {
            let is_server = matches!(node.kind, NodeKind::Server { .. });
            let from_folder = matches!(expects.password, ExpectedPassword::Folder(_));
            own.is_none() && !from_folder && !(is_server && node.password.is_some())
        }
    }
}

fn command_fits(node: &ImportNode, expects: &ExpectedLogin) -> bool {
    let own = &node.own.login_command;
    own.is_none() || not_empty(own) == not_empty(&expects.command)
}

/// `own` can only say that the node asks: until the value is there, or for good.
fn password_fits(node: &ImportNode, expects: &ExpectedLogin) -> bool {
    match expects.password {
        ExpectedPassword::Own => true,
        ExpectedPassword::Ask => node.password.is_none(),
        ExpectedPassword::Folder(_) => node.password.is_none() && node.own.password.is_none(),
    }
}
