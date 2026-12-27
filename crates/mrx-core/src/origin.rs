//! Where an imported folder or server came from. A second import finds it by this.

/// No `Debug`: the key can hold a name out of somebody's file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Origin {
    pub source: OriginSource,
    /// The name of the node in that source. No two nodes of a tree have the same origin.
    pub key: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum OriginSource {
    MremoteNg,
    SshConfig,
}
