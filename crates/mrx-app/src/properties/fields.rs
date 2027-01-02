//! The fields with a text: what they show and what their text means.

mod change;

use std::path::{Path, PathBuf};

use mrx_core::{Node, NodeKind, Resolved, Source, Tree, clean_description, clean_host, clean_name};

use crate::strings;
use crate::visible::visible_text;
pub use change::{Change, inherit_keys, login_with_key, other_keys, put_first, remove_key};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Host,
    Description,
    Port,
    User,
    Key,
    Command,
    Keepalive,
}

/// The ids of the input and of the two parts of the switch.
pub struct Ids {
    pub input: &'static str,
    pub own: &'static str,
    pub inherit: &'static str,
}

impl Field {
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::Host,
        Self::Description,
        Self::Port,
        Self::User,
        Self::Key,
        Self::Command,
        Self::Keepalive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => strings::PROPERTY_NAME,
            Self::Host => strings::PROPERTY_HOST,
            Self::Description => strings::PROPERTY_DESCRIPTION,
            Self::Port => strings::PROPERTY_PORT,
            Self::User => strings::PROPERTY_USER,
            Self::Key => strings::PROPERTY_KEY,
            Self::Command => strings::PROPERTY_COMMAND,
            Self::Keepalive => strings::PROPERTY_KEEPALIVE,
        }
    }

    pub fn ids(self) -> Ids {
        let [input, own, inherit] = match self {
            // These three have no switch.
            Self::Name => ["prop-name", "", ""],
            Self::Host => ["prop-host", "", ""],
            Self::Description => ["prop-description", "", ""],
            Self::Port => ["prop-port", "prop-port-own", "prop-port-inherit"],
            Self::User => ["prop-user", "prop-user-own", "prop-user-inherit"],
            Self::Key => ["prop-key", "prop-key-own", "prop-key-inherit"],
            Self::Command => ["prop-command", "prop-command-own", "prop-command-inherit"],
            Self::Keepalive => [
                "prop-keepalive",
                "prop-keepalive-own",
                "prop-keepalive-inherit",
            ],
        };
        Ids {
            input,
            own,
            inherit,
        }
    }

    /// The text of the node itself. None: it is inherited, or the node has no such field.
    pub fn own_text(self, node: &Node) -> Option<String> {
        let own = &node.own;
        match self {
            Self::Name => Some(visible_text(&node.name)),
            Self::Host => match &node.kind {
                NodeKind::Server { host, .. } => Some(visible_text(host)),
                NodeKind::Folder | NodeKind::Foreign { .. } => None,
            },
            Self::Description => Some(visible_text(&node.description)),
            Self::Port => own.port.map(|port| port.to_string()),
            Self::User => own.user.as_deref().map(visible_text),
            Self::Key => own.key_files.as_deref().map(first_path),
            Self::Command => own.login_command.as_deref().map(visible_text),
            Self::Keepalive => own.keepalive_secs.map(|seconds| seconds.to_string()),
        }
    }

    /// The value that counts, and where it comes from.
    pub fn value(self, node: &Node, settings: &Resolved) -> (String, Source) {
        let is_foreign = matches!(node.kind, NodeKind::Foreign { .. });
        let text = |text: &Option<String>| visible_text(text.as_deref().unwrap_or_default());
        match self {
            Self::Name | Self::Host | Self::Description => (String::new(), Source::Own),
            // The default is the port of SSH.
            Self::Port if is_foreign && settings.port.from == Source::Default => {
                (String::new(), Source::Default)
            }
            Self::Port => (settings.port.value.to_string(), settings.port.from),
            Self::User => (text(&settings.user.value), settings.user.from),
            Self::Key => (
                first_path(&settings.key_files.value),
                settings.key_files.from,
            ),
            Self::Command => (
                text(&settings.login_command.value),
                settings.login_command.from,
            ),
            Self::Keepalive => {
                let seconds = &settings.keepalive_secs;
                (seconds.value.to_string(), seconds.from)
            }
        }
    }

    /// Checks the text and gives the change for it. An empty text inherits again, but of several
    /// keys only the first one goes. `keys`: those of the node now.
    pub fn parse(self, text: &str, keys: &[PathBuf]) -> Result<Change, &'static str> {
        // "Copy as path" in the Windows Explorer puts the path in quotes.
        let text = match self {
            Self::Key => text.trim().trim_matches('"'),
            _ => text.trim(),
        };
        let own = (!text.is_empty()).then(|| text.to_owned());
        Ok(match self {
            Self::Name => Change::Name(clean_name(text).ok_or(strings::NO_NAME)?),
            Self::Host => Change::Host(clean_host(text).ok_or(strings::BAD_HOST)?),
            Self::Description => {
                Change::Description(clean_description(text).ok_or(strings::BAD_DESCRIPTION)?)
            }
            Self::Port => match own.map(|port| port.parse()).transpose() {
                Ok(Some(0)) | Err(_) => return Err(strings::BAD_PORT),
                Ok(port) => Change::own(move |own| own.port = port),
            },
            Self::User => Change::own(move |props| props.user.clone_from(&own)),
            Self::Key => match (own, keys.first()) {
                (Some(path), _) => Change::Key(path.into()),
                (None, Some(first)) => remove_key(first.clone()),
                (None, None) => inherit_keys(),
            },
            Self::Command => Change::own(move |props| props.login_command.clone_from(&own)),
            Self::Keepalive => match own.map(|seconds| seconds.parse()).transpose() {
                Err(_) => return Err(strings::BAD_KEEPALIVE),
                Ok(seconds) => Change::own(move |own| own.keepalive_secs = seconds),
            },
        })
    }
}

fn first_path(paths: &[PathBuf]) -> String {
    let first = paths.first().map(PathBuf::as_path);
    visible_text(&first.unwrap_or(Path::new("")).to_string_lossy())
}

/// How the window names where a value comes from.
pub fn sourced(value: &str, from: Source, tree: &Tree) -> String {
    let value = match value {
        "" => strings::NOTHING_SET,
        value => value,
    };
    match from {
        Source::Default if value != strings::NOTHING_SET => strings::by_default(value),
        Source::Own | Source::Default => value.to_owned(),
        Source::Folder(id) => {
            let folder = tree.get(id).map(|folder| visible_text(&folder.name));
            strings::from_folder(value, &folder.unwrap_or_default())
        }
    }
}
