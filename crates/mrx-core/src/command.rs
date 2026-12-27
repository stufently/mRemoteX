//! The only way to change connections. The window uses it now, an API can later.

mod edit;
mod take_back;
mod undecided;

use std::rc::Rc;

use secrecy::SecretString;

use crate::document::Document;
use crate::import::{Import, ImportOptions, ImportPlan};
use crate::login::changed_logins;
use crate::props::Props;
use crate::tree::NodeId;
use edit::Edit;
pub use edit::can_be_saved;
pub use take_back::Before;
pub use undecided::Undecided;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecretKind {
    Password,
    Passphrase,
}

/// No `Debug`: it can carry a password.
pub enum Command {
    AddFolder {
        parent: Option<NodeId>,
        name: String,
    },
    AddServer {
        parent: Option<NodeId>,
        name: String,
        host: String,
    },
    Rename {
        id: NodeId,
        name: String,
    },
    SetHost {
        id: NodeId,
        host: String,
    },
    /// Kept as one line.
    SetDescription {
        id: NodeId,
        text: String,
    },
    /// Replaces all own settings. A saved secret can stay or go, but not come from
    /// another node.
    SetProps {
        id: NodeId,
        props: Props,
    },
    /// Some: saved under a new id. None: removed, the folder's value counts again.
    SetSecret {
        id: NodeId,
        kind: SecretKind,
        value: Option<SecretString>,
    },
    /// The copy stands right after the original.
    Duplicate {
        id: NodeId,
    },
    /// With everything inside. The session is not touched: a tab can stay open.
    Remove {
        id: NodeId,
    },
    /// `index` is the place among the children of `parent` without the moved node.
    /// Past the end means the end.
    Move {
        id: NodeId,
        parent: Option<NodeId>,
        index: usize,
    },
    /// Adds what is not in the tree yet. The only change to a node that is there: with
    /// `fill_passwords` it can get a password where it asks for one.
    Import {
        import: Rc<Import>,
        options: ImportOptions,
    },
}

/// What to do if a saved password or a key would be used for another login.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoginChange {
    /// Change nothing and return `CommandError::LoginChanges`.
    Refuse,
    /// Somebody has agreed.
    Allow,
}

/// The texts name no server and quote nothing.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum CommandError {
    /// Also for the host of a folder or of a foreign connection.
    #[error("no such folder or server")]
    NoSuchNode,
    #[error("the name is empty")]
    EmptyName,
    #[error("the host is not valid")]
    BadHost,
    #[error("the port is not a number from 1 to 65535")]
    BadPort,
    #[error("a description has at most 4096 bytes")]
    BadDescription,
    #[error("a folder cannot move into itself")]
    IntoItself,
    #[error("a server cannot contain anything")]
    ParentIsServer,
    #[error("the folders are nested too deeply")]
    TooDeep,
    #[error("the saved password belongs to something else")]
    UnknownSecret,
    #[error("a saved password is one line of at most 4096 bytes")]
    BadPassword,
    /// A wrong order, an unknown folder, the same origin twice, a login that contradicts
    /// itself, or more than an import can have.
    #[error("the list of the import is not valid")]
    BadImport,
    /// These servers would log in differently and without a question.
    #[error("saved passwords or keys would be used for another login")]
    LoginChanges(Vec<NodeId>),
}

impl Document {
    /// Some: the node that was created. After an error nothing has changed.
    pub fn apply(
        &mut self,
        command: Command,
        logins: LoginChange,
    ) -> Result<Option<NodeId>, CommandError> {
        let mut edit = Edit::new(self);
        // The node whose servers can get another login that nobody has just chosen.
        let mut check = None;
        let mut created = None;
        match command {
            Command::AddFolder { parent, name } => created = Some(edit.add_folder(parent, &name)?),
            Command::AddServer { parent, name, host } => {
                created = Some(edit.add_server(parent, &name, &host)?);
            }
            Command::Rename { id, name } => edit.rename(id, &name)?,
            Command::SetHost { id, host } => {
                edit.set_host(id, &host)?;
                check = Some(id);
            }
            Command::SetDescription { id, text } => edit.set_description(id, &text)?,
            Command::SetProps { id, props } => {
                edit.set_props(id, props)?;
                check = Some(id);
            }
            Command::SetSecret { id, kind, value } => {
                // A new value was typed a moment ago. Without one a server can fall back
                // to the password of a folder.
                check = value.is_none().then_some(id);
                edit.set_secret(id, kind, value)?;
            }
            Command::Duplicate { id } => created = Some(edit.duplicate(id)?),
            Command::Remove { id } => edit.remove(id)?,
            Command::Move { id, parent, index } => {
                edit.relocate(id, parent, index)?;
                check = Some(id);
            }
            // Nobody else's login changes: known nodes stay, and new ones are compared.
            Command::Import { import, options } => {
                edit.import(&import, options)?;
            }
        }
        let (tree, added) = edit.finish();
        if let (LoginChange::Refuse, Some(id)) = (logins, check) {
            let servers = changed_logins(&self.tree, &tree, id);
            if !servers.is_empty() {
                return Err(CommandError::LoginChanges(servers));
            }
        }
        self.tree = tree;
        self.secrets.update(added, &self.tree);
        Ok(created)
    }

    /// What `Command::Import` would do now: the same calculation on a copy, with the same
    /// errors.
    pub fn plan_import(
        &self,
        import: &Import,
        options: ImportOptions,
    ) -> Result<ImportPlan, CommandError> {
        Edit::new(self).import(import, options)
    }
}
