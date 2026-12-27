//! How much a list can have. It is the size of the texts as they came that counts.

use secrecy::ExposeSecret;

use crate::address::is_control_or_break;
use crate::command::CommandError;
use crate::import::{
    Expect, ExpectedPassword, Import, ImportNode, MAX_IMPORT_NODES, MAX_IMPORT_TEXT_BYTES,
    MAX_IMPORT_VALUE_BYTES,
};
use crate::tree::NodeKind;

/// Every key file is a line of its own in the files of `mrx-store`, and in the deepest
/// folder most of it is indentation: about 140 bytes. A text counts half of what it can take.
const KEY_LINE_BYTES: usize = 80;

/// The size of all texts.
pub(super) fn check(import: &Import) -> Result<usize, CommandError> {
    if import.nodes.len() > MAX_IMPORT_NODES {
        return Err(CommandError::BadImport);
    }
    let mut total = 0;
    for node in &import.nodes {
        for (bytes, error) in sizes(node) {
            if bytes > MAX_IMPORT_VALUE_BYTES {
                return Err(error);
            }
            total += bytes;
        }
        if total > MAX_IMPORT_TEXT_BYTES {
            return Err(CommandError::BadImport);
        }
        if lines(node).any(|text| text.contains(is_control_or_break)) {
            return Err(CommandError::BadImport);
        }
    }
    Ok(total)
}

impl ImportNode {
    /// What the node counts towards `MAX_IMPORT_TEXT_BYTES`.
    pub fn text_bytes(&self) -> usize {
        sizes(self).map(|(bytes, _)| bytes).sum()
    }
}

/// Users and commands. Nobody would see the second line of a command.
fn lines(node: &ImportNode) -> impl Iterator<Item = &str> {
    let (user, command) = match &node.expects {
        Some(expects) => {
            let user = match &expects.user {
                Expect::Exactly(user) => user.as_deref(),
                Expect::FromFolder => None,
            };
            (user, expects.command.as_deref())
        }
        None => (None, None),
    };
    let own = [&node.own.user, &node.own.login_command];
    let own = own.into_iter().filter_map(|text| text.as_deref());
    own.chain(user).chain(command)
}

/// Of every text, with the error if it is too long.
fn sizes(node: &ImportNode) -> impl Iterator<Item = (usize, CommandError)> {
    let password_from = node.expects.as_ref().and_then(|it| match &it.password {
        ExpectedPassword::Folder(origin) => Some(origin),
        ExpectedPassword::Own | ExpectedPassword::Ask => None,
    });
    let origins = [Some(&node.origin), node.parent.as_ref(), password_from];
    let (protocol, host) = match &node.kind {
        NodeKind::Folder => ("", ""),
        NodeKind::Server { host, .. } => ("", host.as_str()),
        NodeKind::Foreign { protocol, host } => (protocol.as_str(), host.as_str()),
    };
    let password = node.password.as_ref();
    let password = password.map_or(0, |value| value.expose_secret().len());
    let others = origins.into_iter().flatten().map(|origin| origin.key.len());
    let others = others.chain([node.name.len(), protocol.len()]);
    let others = others.chain(lines(node).map(str::len));
    let keys = node.own.key_files.iter();
    let others = others.chain(keys.flat_map(|keys| {
        // The list itself is two lines more.
        let lines = std::iter::repeat_n(KEY_LINE_BYTES, keys.len() + 2);
        lines.chain(keys.iter().map(|path| path.as_os_str().len()))
    }));
    let others = others.map(|bytes| (bytes, CommandError::BadImport));
    others.chain([
        (node.description.len(), CommandError::BadDescription),
        (host.len(), CommandError::BadHost),
        (password, CommandError::BadPassword),
    ])
}
