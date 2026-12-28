//! Files that mRemoteNG 1.76.20 and 1.78.2 have saved themselves. The same was typed into both, and
//! everything in them is made up.

use mrx_core::{Document, NodeId, NodeKind, Secret};
use mrx_import::{ConfCons, Contents, OpenError, Protection};
use secrecy::{ExposeSecret, SecretString};

use crate::check::{import, read_with};

const MASTER: &str = "Test-Master-1";

/// Of one version: without a password, with one, and encrypted as a whole.
const VERSIONS: [[&[u8]; 3]; 2] = [
    [
        include_bytes!("../data/saved/test-plain.xml"),
        include_bytes!("../data/saved/test-master.xml"),
        include_bytes!("../data/saved/test-full.xml"),
    ],
    [
        include_bytes!("../data/saved/test-178-plain.xml"),
        include_bytes!("../data/saved/test-178-master.xml"),
        include_bytes!("../data/saved/test-178-full.xml"),
    ],
];

fn open(bytes: &[u8]) -> ConfCons {
    ConfCons::open(bytes).ok().unwrap()
}

/// With all passwords.
fn read(bytes: &[u8]) -> Contents {
    let file = open(bytes);
    let master = match file.protection() {
        Protection::Master => Some(SecretString::from(MASTER)),
        Protection::Standard | Protection::Unreadable => None,
    };
    let key = file.key(master.as_ref()).ok().unwrap();
    let mut contents = read_with(&file, Some(&key));
    contents.read_passwords(&key, &|_, _| true).unwrap();
    contents
}

/// Every node with what counts for it in the end: depth and name, kind and address, port, user,
/// password, description.
fn rows(doc: &Document) -> Vec<String> {
    let mut rows = Vec::new();
    let mut add = |id: NodeId, depth: usize| {
        let node = doc.tree.get(id).unwrap();
        let now = doc.tree.resolve(id).unwrap();
        let kind = match &node.kind {
            NodeKind::Folder => "folder".to_owned(),
            NodeKind::Server { host, .. } => format!("SSH {host}"),
            NodeKind::Foreign { protocol, host } => format!("{protocol} {host}"),
        };
        let password = match now.password.value {
            Secret::Ask => "",
            Secret::Saved(id) => doc.secrets.get(id).unwrap().expose_secret(),
        };
        rows.push(format!(
            "{}{} | {kind} | {} | {} | {password} | {}",
            "  ".repeat(depth),
            node.name,
            now.port.value,
            now.user.value.unwrap_or_default(),
            node.description,
        ));
    };
    walk(doc, None, 0, &mut add);
    rows
}

fn walk(doc: &Document, folder: Option<NodeId>, depth: usize, add: &mut impl FnMut(NodeId, usize)) {
    for &id in doc.tree.children(folder) {
        add(id, depth);
        walk(doc, Some(id), depth + 1, add);
    }
}

/// A rewrite of the line ends, by git for example, would make other files of them.
#[test]
fn files_are_as_they_were_saved() {
    let sizes = VERSIONS.map(|files| files.map(<[u8]>::len));
    assert_eq!(sizes, [[18_103, 18_099, 23_984], [13_678, 13_674, 18_085]]);
}

#[test]
fn everything_that_was_typed_comes() {
    for file in VERSIONS.into_iter().flatten() {
        let contents = read(file);
        assert!(contents.notes.is_empty(), "{:?}", contents.notes);
        let mut doc = Document::default();
        let plan = import(&mut doc, contents.import, false);
        assert_eq!(
            rows(&doc),
            [
                "Prod | folder | 2222 | admin | Folder-Pass-1 | ",
                "  EU | folder | 2222 | admin | Folder-Pass-1 | ",
                "    web-02 | SSH 192.0.2.20 | 2222 | admin | Folder-Pass-1 | ",
                "  web-01 | SSH 192.0.2.10 | 22 | root | Test-Pass-1 | Тестовый сервер",
                "db-01 | SSH db.example.com | 22 | Иван | Пароль<&>2 | ",
                "win-01 | RDP 192.0.2.30 | 3389 | user | Rdp-Pass-1 | ",
            ]
        );
        assert_eq!((plan.folders, plan.servers), (2, 3));
        assert!(plan.foreign == [("RDP".to_owned(), 1)].into());
        assert_eq!(plan.passwords, 4);
    }
}

#[test]
fn only_the_right_password_opens_a_file() {
    for files in VERSIONS {
        let expected = [Protection::Standard, Protection::Master, Protection::Master];
        for (place, (bytes, expected)) in files.into_iter().zip(expected).enumerate() {
            let file = open(bytes);
            assert_eq!(file.protection(), expected);
            let wrong = SecretString::from("Test-Master-2");
            assert!(file.key(Some(&wrong)).is_err());
            let is_whole = place == 2;
            assert_eq!(file.is_fully_encrypted(), is_whole);
            let error = file.contents(None).err();
            assert_eq!(error, is_whole.then_some(OpenError::NeedsPassword));
        }
    }
}

/// The same file, and the one that was saved with other settings after it.
#[test]
fn second_import_brings_no_doubles() {
    for [plain, master, full] in VERSIONS {
        for (first, second) in [(plain, plain), (plain, master), (master, full)] {
            let mut doc = Document::default();
            import(&mut doc, read(first).import, true);
            let before = doc.clone();
            let plan = import(&mut doc, read(second).import, true);
            assert_eq!(plan.known, 6);
            assert!(!plan.changes_anything() && doc == before);
        }
    }
}
