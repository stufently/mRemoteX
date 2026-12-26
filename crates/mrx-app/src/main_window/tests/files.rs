//! Data folders for the tests, made with `mrx-store`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use mrx_core::{Command, Document, HostRecord, LoginChange};
use mrx_store::{
    Content, DataKey, Kdf, NoProtector, Opened, Part, Store, seal, wrap_with_password,
};
use tempfile::TempDir;
use tokio::sync::mpsc;

use super::*;
use crate::saver::tests::Jobs;
use crate::saver::{News, Saver};

pub const MASTER: &str = "correct horse battery";
/// What must not be seen without the password.
pub const NAMES: [&str; 3] = ["Prod-folder", "web-01", "192.0.2.10"];

/// All but the lock: Windows does not let anybody read it.
pub fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap());
    let names = entries.map(|entry| entry.file_name().into_string().unwrap());
    let data = names.filter(|name| !name.starts_with("instance."));
    data.map(|name| (name.clone(), fs::read(dir.join(name)).unwrap()))
        .collect()
}

pub fn ready(dir: &Path) -> (Box<Store>, Document) {
    match mrx_store::open(dir, Arc::new(NoProtector)) {
        Ok(Opened::Ready(store, document, _)) => (store, document),
        _ => panic!("it does not open"),
    }
}

pub fn add_server(name: &str, host: &str) -> Command {
    Command::AddServer {
        parent: None,
        name: name.into(),
        host: host.into(),
    }
}

pub fn save_tree(store: &mut Store, document: &Document) {
    let (tree, secrets) = (document.tree.clone(), document.secrets.clone());
    store.save(Part::Connections { tree, secrets }).unwrap();
}

/// A folder with `NAMES`, twice saved, so that there are previous copies.
pub fn folder() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fill(dir.path());
    dir
}

fn fill(dir: &Path) -> Box<Store> {
    let (mut store, mut document) = ready(dir);
    let folder = Command::AddFolder {
        parent: None,
        name: NAMES[0].into(),
    };
    document.apply(folder, LoginChange::Refuse).unwrap();
    save_tree(&mut store, &document);
    let server = add_server(NAMES[1], NAMES[2]);
    document.apply(server, LoginChange::Refuse).unwrap();
    save_tree(&mut store, &document);
    let known = HostRecord {
        host: NAMES[2].into(),
        port: 22,
        key: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+"
            .into(),
    };
    for hosts in [Vec::new(), vec![known]] {
        store.save(Part::KnownHosts(hosts)).unwrap();
    }
    store
}

/// The same with a master password.
pub fn vault() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let set = fill(dir.path()).set_master_password_with(&MASTER.into(), &[], Kdf::MIN);
    assert!(set.is_ok());
    dir
}

/// A valid file with the password `MASTER`, whatever is in it.
pub fn vault_with(json: &[u8]) -> Vec<u8> {
    let key = DataKey::random().unwrap();
    let slot = wrap_with_password(&key, &MASTER.into(), Kdf::MIN).unwrap();
    seal(Content::Vault, &slot, &key, json).unwrap()
}

/// A master password and next to it open files that the vault does not know.
pub fn conflict() -> TempDir {
    let (dir, open) = (vault(), folder());
    let name = "connections.json";
    fs::copy(open.path().join(name), dir.path().join(name)).unwrap();
    dir
}

impl Fixture {
    pub async fn with_folder(dir: TempDir, cx: &mut TestAppContext) -> Self {
        let start = fixture::open_folder(dir.path().into());
        let fixture = Self::open(dir, start, cx).await;
        fixture.wait_for_an_answer(cx);
        fixture
    }

    /// The folder is read as always, but the test gets all jobs and sends all news.
    pub async fn with_jobs(
        dir: TempDir,
        cx: &mut TestAppContext,
    ) -> (Self, Jobs, mpsc::UnboundedSender<News>) {
        let (mut start, end) = fixture::open_folder(dir.path().into());
        let (saver, jobs) = Saver::idle();
        let (sender, news) = mpsc::unbounded_channel();
        start.saver = Some((saver, news));
        let fixture = Self::open(dir, (start, end), cx).await;
        fixture.wait_for_an_answer(cx);
        (fixture, jobs, sender)
    }

    /// Changes the document, as the tree of task 13 will do.
    pub fn add_server(&self, name: &str, cx: &mut TestAppContext) {
        let workspace = self.workspace(cx).expect("the data is not open");
        let command = add_server(name, "192.0.2.99");
        let created = workspace.update(cx, |workspace, cx| {
            workspace.run(command, LoginChange::Refuse, cx)
        });
        assert!(created.unwrap().is_some());
        cx.run_until_parked();
    }

    /// Types it and presses Enter. Does not wait.
    pub fn enter(&self, password: &str, cx: &mut TestAppContext) {
        self.type_into("master-password", password, cx);
        self.press("enter", cx);
    }

    pub fn servers(&self, cx: &TestAppContext) -> usize {
        let workspace = self.workspace(cx).expect("the data is not open");
        workspace.read_with(cx, |workspace, _| {
            workspace.document.tree.find(NAMES[1]).len()
        })
    }
}
