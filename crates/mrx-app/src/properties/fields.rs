//! The fields with a text: what they show and what their text means.

use std::path::{Path, PathBuf};

use mrx_core::{Node, NodeKind, Props, Resolved, Source, Tree, clean_host, clean_name};

use crate::strings;
use crate::visible::visible_text;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Host,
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
    pub const ALL: [Self; 7] = [
        Self::Name,
        Self::Host,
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
            Self::Port => strings::PROPERTY_PORT,
            Self::User => strings::PROPERTY_USER,
            Self::Key => strings::PROPERTY_KEY,
            Self::Command => strings::PROPERTY_COMMAND,
            Self::Keepalive => strings::PROPERTY_KEEPALIVE,
        }
    }

    pub fn ids(self) -> Ids {
        let [input, own, inherit] = match self {
            // These two have no switch.
            Self::Name => ["prop-name", "", ""],
            Self::Host => ["prop-host", "", ""],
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
            Self::Port => own.port.map(|port| port.to_string()),
            Self::User => own.user.as_deref().map(visible_text),
            Self::Key => own.key_files.as_deref().map(first_path),
            Self::Command => own.login_command.as_deref().map(visible_text),
            Self::Keepalive => own.keepalive_secs.map(|seconds| seconds.to_string()),
        }
    }

    /// The value that counts, and where it comes from.
    pub fn value(self, settings: &Resolved) -> (String, Source) {
        let text = |text: &Option<String>| visible_text(text.as_deref().unwrap_or_default());
        match self {
            Self::Name | Self::Host => (String::new(), Source::Own),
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

    /// Checks the text and gives the change for it. An empty text inherits again.
    pub fn parse(self, text: &str) -> Result<Change, &'static str> {
        // "Copy as path" in the Windows Explorer puts the path in quotes.
        let text = match self {
            Self::Key => text.trim().trim_matches('"'),
            _ => text.trim(),
        };
        let own = (!text.is_empty()).then(|| text.to_owned());
        Ok(match self {
            Self::Name => Change::Name(clean_name(text).ok_or(strings::NO_NAME)?),
            Self::Host => Change::Host(clean_host(text).ok_or(strings::BAD_HOST)?),
            Self::Port => match own.map(|port| port.parse()).transpose() {
                Ok(Some(0)) | Err(_) => return Err(strings::BAD_PORT),
                Ok(port) => Change::own(move |own| own.port = port),
            },
            Self::User => Change::own(move |props| props.user.clone_from(&own)),
            Self::Key => key_file(own.map(PathBuf::from)),
            Self::Command => Change::own(move |props| props.login_command.clone_from(&own)),
            Self::Keepalive => match own.map(|seconds| seconds.parse()).transpose() {
                Err(_) => return Err(strings::BAD_KEEPALIVE),
                Ok(seconds) => Change::own(move |own| own.keepalive_secs = seconds),
            },
        })
    }
}

/// One change of a node. It works on the node as it is when the change is made.
pub enum Change {
    Name(String),
    Host(String),
    Own(Box<dyn Fn(&mut Props)>),
}

impl Change {
    pub fn own(change: impl Fn(&mut Props) + 'static) -> Self {
        Self::Own(Box::new(change))
    }
}

/// A passphrase opens the key that it was saved for, so it goes with that key.
pub fn key_file(path: Option<PathBuf>) -> Change {
    Change::own(move |own| {
        let files = path.clone().map(|path| vec![path]);
        if own.key_files != files {
            own.passphrase = None;
        }
        own.key_files = files;
    })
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
