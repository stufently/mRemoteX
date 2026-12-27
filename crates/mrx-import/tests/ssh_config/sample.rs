//! A home folder with its `.ssh`, and short ways to look at what was read.

use std::fs;
use std::path::{Path, PathBuf};

use mrx_core::{ImportNode, NodeKind};
use mrx_import::{Contents, Machine, NoteKind, SshConfigError, read_ssh_config};
use tempfile::TempDir;

pub struct Home {
    /// Goes away with it.
    _around: TempDir,
    path: PathBuf,
}

impl Home {
    pub fn new() -> Self {
        Self::named("home")
    }

    /// The last part of its path.
    pub fn named(name: &str) -> Self {
        let around = tempfile::tempdir().unwrap();
        let path = around.path().join(name);
        fs::create_dir_all(path.join(".ssh")).unwrap();
        Self {
            _around: around,
            path,
        }
    }

    /// The same folder, with another path to it.
    #[cfg(windows)]
    pub fn verbatim(mut self) -> Self {
        self.path = format!(r"\\?\{}", self.path.display()).into();
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// In `.ssh`.
    pub fn ssh(&self, name: &str) -> PathBuf {
        self.path().join(".ssh").join(name)
    }

    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) -> PathBuf {
        let path = self.ssh(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    pub fn machine(&self) -> Machine {
        let home = self.path().to_str().unwrap();
        let env = [
            ("HOME", home),
            ("APPDATA", "/data"),
            ("SECRET_TOKEN", "hunter2"),
        ];
        let env = env.map(|(name, value)| (name.to_owned(), value.to_owned()));
        Machine {
            home: home.into(),
            user: "tester".to_owned(),
            env: env.into(),
        }
    }

    pub fn try_read(&self, text: impl AsRef<[u8]>) -> Result<Contents, SshConfigError> {
        read_ssh_config(&self.write("config", text), &self.machine())
    }

    pub fn read(&self, text: impl AsRef<[u8]>) -> Contents {
        self.try_read(text).ok().unwrap()
    }
}

pub fn read(text: &str) -> Contents {
    Home::new().read(text)
}

pub fn error(text: impl AsRef<[u8]>) -> Option<SshConfigError> {
    Home::new().try_read(text).err()
}

pub fn server<'a>(contents: &'a Contents, name: &str) -> &'a ImportNode {
    let mut nodes = contents.import.nodes.iter().skip(1);
    nodes.find(|node| node.name == name).unwrap()
}

/// Without the folder.
pub fn servers(contents: &Contents) -> Vec<&str> {
    let nodes = contents.import.nodes.iter().skip(1);
    nodes.map(|node| &*node.name).collect()
}

/// `user@host:port`, with nothing for what the file does not say.
pub fn login(contents: &Contents, name: &str) -> String {
    let node = server(contents, name);
    let NodeKind::Server { host, .. } = &node.kind else {
        panic!("{name} is no server");
    };
    let user = node.own.user.as_ref().map(|user| format!("{user}@"));
    let port = node.own.port.map(|port| format!(":{port}"));
    format!(
        "{}{host}{}",
        user.unwrap_or_default(),
        port.unwrap_or_default()
    )
}

/// Paths as texts with `/`. None: the file names none.
pub fn keys(contents: &Contents, name: &str) -> Option<Vec<String>> {
    let keys = server(contents, name).own.key_files.as_ref()?;
    let text = |path: &PathBuf| path.to_str().unwrap().replace('\\', "/");
    Some(keys.iter().map(text).collect())
}

pub fn names<'a>(contents: &'a Contents, kind: &NoteKind) -> Vec<&'a str> {
    let notes = contents.notes.iter().filter(|note| note.kind == *kind);
    notes.flat_map(|note| &note.names).map(|it| &**it).collect()
}
