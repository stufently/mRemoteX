//! Documents, accounts and folders for the tests of the store.
#![allow(dead_code)] // Every test file uses only a part of it.

mod master;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use mrx_core::{
    Command, Document, HostRecord, LoginChange, NodeId, NodeKind, SavedTab, SecretId, SecretKind,
    SecretSource,
};
use mrx_store::{
    Content, DataKey, Kdf, KeyProtector, KeySlot, Opened, Part, Problem, ProtectError, Recovery,
    Store, Warning, seal,
};
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

#[allow(unused_imports)] // As above.
pub use master::*;

pub type Files = BTreeMap<String, Vec<u8>>;

/// A system where every account has its own key. Of course it protects nothing.
pub struct FakeProtector(pub &'static str);

impl KeyProtector for FakeProtector {
    fn protect(&self, key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        let mut blob = format!("{}:", self.0).into_bytes();
        blob.extend(key.iter().map(|byte| byte ^ 0xA5));
        Ok(blob)
    }

    fn unprotect(&self, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        let account = format!("{}:", self.0).into_bytes();
        let key = blob.strip_prefix(account.as_slice());
        let key = key.ok_or(ProtectError::Refused { code: 13 })?;
        Ok(Zeroizing::new(key.iter().map(|byte| byte ^ 0xA5).collect()))
    }
}

/// A system that gives something, but not the key.
pub struct WrongKey(pub usize);

impl KeyProtector for WrongKey {
    fn protect(&self, _key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        Err(ProtectError::Refused { code: 1 })
    }

    fn unprotect(&self, _blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        Ok(Zeroizing::new(vec![7; self.0]))
    }
}

pub fn home() -> Arc<dyn KeyProtector> {
    Arc::new(FakeProtector("home"))
}

pub fn ready(opened: Opened) -> (Box<Store>, Document, Vec<Warning>) {
    match opened {
        Opened::Ready(store, document, warnings) => (store, document, warnings),
        Opened::Locked(_) => panic!("there is a vault"),
        Opened::Problem(recovery) => panic!("{:?}", recovery.problem()),
    }
}

pub fn open(dir: &Path) -> (Box<Store>, Document, Vec<Warning>) {
    ready(mrx_store::open(dir, home()).unwrap())
}

pub fn recovery(opened: Opened) -> Box<Recovery> {
    match opened {
        Opened::Problem(recovery) => recovery,
        Opened::Ready(..) => panic!("everything is fine"),
        Opened::Locked(_) => panic!("there is a vault"),
    }
}

pub fn problem(opened: Opened) -> Problem {
    *recovery(opened).problem()
}

/// All but the lock: Windows does not let anybody read it.
pub fn files(dir: &Path) -> Files {
    let entries = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap());
    let names = entries.map(|entry| entry.file_name().into_string().unwrap());
    let data = names.filter(|name| !name.starts_with("instance."));
    data.map(|name| (name.clone(), fs::read(dir.join(name)).unwrap()))
        .collect()
}

/// The files whose names start so, without the time at the end.
pub fn named(files: &Files, start: &str) -> Vec<Vec<u8>> {
    let found = files.iter().filter(|(name, _)| name.starts_with(start));
    found.map(|(_, content)| content.clone()).collect()
}

pub fn connections(document: &Document) -> Part {
    Part::Connections {
        tree: document.tree.clone(),
        secrets: document.secrets.clone(),
    }
}

pub fn save_all(store: &mut Store, document: &Document) {
    store.save(connections(document)).unwrap();
    store
        .save(Part::KnownHosts(document.known_hosts.clone()))
        .unwrap();
    store.save(Part::Session(document.session.clone())).unwrap();
}

pub fn run(document: &mut Document, command: Command) -> Option<NodeId> {
    document.apply(command, LoginChange::Allow).unwrap()
}

pub fn server(document: &mut Document, host: &str) -> NodeId {
    let command = Command::AddServer {
        parent: None,
        name: host.to_owned(),
        host: host.to_owned(),
    };
    run(document, command).unwrap()
}

pub fn set_host(document: &mut Document, id: NodeId, host: &str) {
    let host = host.to_owned();
    run(document, Command::SetHost { id, host });
}

pub fn set_password(document: &mut Document, id: NodeId, value: Option<&str>) {
    let kind = SecretKind::Password;
    let value = value.map(SecretString::from);
    run(document, Command::SetSecret { id, kind, value });
}

pub fn password_id(document: &Document, id: NodeId) -> Option<SecretId> {
    match document.tree.get(id).unwrap().own.password {
        Some(SecretSource::Saved(secret)) => Some(secret),
        Some(SecretSource::Ask) | None => None,
    }
}

/// What a login would use without a question.
pub fn password(document: &Document, id: NodeId) -> Option<&str> {
    let value = document.secrets.get(password_id(document, id)?)?;
    Some(value.expose_secret())
}

pub fn host(document: &Document, id: NodeId) -> &str {
    match &document.tree.get(id).unwrap().kind {
        NodeKind::Server { host, .. } => host,
        NodeKind::Folder | NodeKind::Foreign { .. } => panic!("not a server"),
    }
}

pub fn host_key(host: &str) -> HostRecord {
    HostRecord {
        host: host.to_owned(),
        port: 22,
        key: format!("ssh-ed25519 {host}"),
    }
}

/// A server with a password, a trusted key and a tab.
pub fn example() -> (Document, NodeId) {
    let mut document = Document::default();
    let id = server(&mut document, "a.example");
    set_password(&mut document, id, Some("one"));
    document.known_hosts = vec![host_key("a.example")];
    document.session.tabs = vec![SavedTab::Server(id)];
    (document, id)
}

/// A sign of a vault that nobody can open.
pub fn vault() -> Vec<u8> {
    let slot = KeySlot::Argon2id {
        kdf: Kdf::MIN,
        salt: [1; 16],
        nonce: [1; 12],
        wrapped: [1; 48],
    };
    let key = DataKey::random().unwrap();
    seal(Content::Vault, &slot, &key, b"{}").unwrap()
}
