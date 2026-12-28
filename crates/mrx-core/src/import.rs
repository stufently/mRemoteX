//! What was read from the file of another program: a list of nodes, and what of it is new.
//!
//! `Import`, `ImportNode`, `ExpectedLogin` and `ImportPlan` have no `Debug`: they hold names,
//! addresses and passwords out of that file.

use std::collections::BTreeMap;

use secrecy::SecretString;

use crate::origin::Origin;
use crate::props::Props;
use crate::tree::NodeKind;

/// Whoever makes an `Import` can stop reading here: a bigger one is refused. With the most
/// text and in the deepest folder this many still fit into the files of `mrx-store`.
pub const MAX_IMPORT_NODES: usize = 15_000;
/// Of each text of a node, as it is in the list.
pub const MAX_IMPORT_VALUE_BYTES: usize = 4096;
/// Of all texts of the list together, with the parents and `expects`: a long text that many
/// servers inherit can end up in each of them. A key file counts for more than its path.
pub const MAX_IMPORT_TEXT_BYTES: usize = 8 * 1024 * 1024;

pub struct Import {
    /// A folder comes before what is in it. No two nodes have the same origin.
    pub nodes: Vec<ImportNode>,
    /// A new folder is added only if something new comes into it. Without this, one that is
    /// empty in the list is added, too, but never one with only known nodes: it has another
    /// name now.
    pub skip_empty_folders: bool,
}

pub struct ImportNode {
    pub origin: Origin,
    /// A folder of the same list. None: at the top.
    pub parent: Option<Origin>,
    pub name: String,
    pub description: String,
    pub kind: NodeKind,
    /// Without saved secrets: `password` has the value. What is set here says the same as
    /// `expects`. A user and a command are one line without control characters.
    pub own: Props,
    pub password: Option<SecretString>,
    /// Servers and foreign connections must have it. For the second kind only the password
    /// is compared when they are added.
    pub expects: Option<ExpectedLogin>,
}

/// How the node logs in according to the file. The tree can have changed since the last
/// import: what a new server would get differently is written to the server itself. So is the
/// user of a new folder that comes with a password.
pub struct ExpectedLogin {
    pub port: Expect<u16>,
    /// None: the file names no user.
    pub user: Expect<Option<String>>,
    /// Sent after the login. None: nothing.
    pub command: Option<String>,
    pub password: ExpectedPassword,
}

#[derive(Clone, PartialEq)]
pub enum Expect<T> {
    Exactly(T),
    /// Whatever the folder in the tree says now. Only for a user, and never next to an own
    /// user, an own password of a server or the password of a folder: that one would go out
    /// under a name it does not belong to.
    FromFolder,
}

#[derive(Clone, PartialEq)]
pub enum ExpectedPassword {
    /// Its own. Without a value, because it could not be read, the server asks.
    Own,
    Ask,
    /// The one of this folder above the node, also after somebody has changed it there, but
    /// only while the folder has the same user as in the list.
    Folder(Origin),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImportOptions {
    /// Take the commands that run after the login. Without it no new server runs one.
    pub commands: bool,
    /// Give known nodes a password that they ask for now, if their login is the same.
    pub fill_passwords: bool,
}

/// What `Command::Import` would do with the document of now.
#[derive(Clone, PartialEq, Default)]
pub struct ImportPlan {
    /// New ones, as `servers` and `foreign`.
    pub folders: usize,
    pub servers: usize,
    /// By protocol.
    pub foreign: BTreeMap<String, usize>,
    /// Already in the tree. They stay where and as they are, apart from `filled`.
    pub known: usize,
    /// New ones that would be below `MAX_DEPTH`, with everything inside. They are left out.
    pub too_deep: Vec<Origin>,
    /// New nodes that come with a saved password.
    pub passwords: usize,
    /// Known nodes that get a password.
    pub filled: usize,
    /// New nodes that would have got the password of another folder than in the file, or the
    /// one of a folder that has another user now. They ask for one.
    pub foreign_password: Vec<Origin>,
    /// New servers without a user, of their own or from a folder: nobody can log in to them yet.
    pub no_user: Vec<Origin>,
    /// New nodes that have a command in the file, whether the options take it or not.
    pub commands: usize,
    /// The same of known nodes, which keep what they have.
    pub known_commands: usize,
}

impl ImportPlan {
    pub fn changes_anything(&self) -> bool {
        self.folders + self.servers + self.filled > 0 || !self.foreign.is_empty()
    }
}
