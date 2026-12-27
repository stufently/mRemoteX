//! The biggest import still fits into the files.

use std::rc::Rc;

use mrx_core::{
    AuthKind, Command, Expect, ExpectedLogin, ExpectedPassword, Import, ImportNode, ImportOptions,
    MAX_DEPTH, MAX_IMPORT_NODES, MAX_IMPORT_TEXT_BYTES, NodeKind, Origin, OriginSource, Props,
    Protocol,
};
use mrx_store::{MAX_FILE, Sums, vault_to_json};

use super::*;

fn origin(number: usize) -> Origin {
    Origin {
        source: OriginSource::MremoteNg,
        key: number.to_string(),
    }
}

fn folder_in(parent: Option<usize>, number: usize) -> ImportNode {
    ImportNode {
        origin: origin(number),
        parent: parent.map(origin),
        name: "f".to_owned(),
        description: String::new(),
        kind: NodeKind::Folder,
        own: Props::default(),
        password: None,
        expects: None,
    }
}

/// With everything that a file of mRemoteNG can say about it.
fn server_in(parent: usize, number: usize) -> ImportNode {
    let (port, user, command) = (22, Some("u".to_owned()), Some("c".to_owned()));
    ImportNode {
        kind: NodeKind::Server {
            protocol: Protocol::Ssh,
            host: "h".to_owned(),
        },
        own: Props {
            port: Some(port),
            user: user.clone(),
            login_command: command.clone(),
            ..Props::default()
        },
        password: Some("p".into()),
        expects: Some(ExpectedLogin {
            port: Expect::Exactly(port),
            user: Expect::Exactly(user),
            command,
            password: ExpectedPassword::Own,
        }),
        ..folder_in(Some(parent), number)
    }
}

/// All servers in the deepest folder, where every line is indented the most, and as much
/// text as there can be, of signs that take two bytes in JSON.
fn biggest() -> Import {
    let folders = (0..MAX_DEPTH - 1).map(|number| folder_in(number.checked_sub(1), number));
    let mut nodes: Vec<_> = folders.collect();
    let servers = MAX_DEPTH - 1..MAX_IMPORT_NODES;
    nodes.extend(servers.map(|number| server_in(MAX_DEPTH - 2, number)));
    fill(&mut nodes);
    Import {
        nodes,
        skip_empty_folders: false,
    }
}

fn fill(nodes: &mut [ImportNode]) {
    let used: usize = nodes.iter().map(ImportNode::text_bytes).sum();
    let each = (MAX_IMPORT_TEXT_BYTES - used) / nodes.len();
    for node in nodes {
        node.description = "\"".repeat(each);
    }
}

/// As `biggest`, with so many key files at each server as long as there is room. Their
/// paths are short: most of what they take in the file is not their text.
fn with_keys(count: usize) -> Import {
    let mut import = biggest();
    let mut left = MAX_IMPORT_TEXT_BYTES;
    for node in &mut import.nodes {
        node.description.clear();
        left -= node.text_bytes();
    }
    for node in import.nodes.iter_mut().skip(MAX_DEPTH - 1) {
        let before = node.text_bytes();
        node.own.key_files = Some(vec!["k".into(); count]);
        let more = node.text_bytes() - before;
        if more > left {
            node.own.key_files = None;
            break;
        }
        node.own.auth = Some(AuthKind::KeyFile);
        left -= more;
    }
    fill(&mut import.nodes);
    import
}

fn added(import: Import) -> Document {
    let options = ImportOptions {
        commands: true,
        fill_passwords: true,
    };
    let import = Rc::new(import);
    let mut document = Document::default();
    let plan = document.plan_import(&import, options).ok().unwrap();
    assert_eq!(
        (plan.servers, plan.too_deep.len()),
        (MAX_IMPORT_NODES - 31, 0)
    );
    run(&mut document, Command::Import { import, options });
    document
}

/// The vault is the bigger file: it has the passwords, too.
fn vault_bytes(document: &Document) -> usize {
    vault_to_json(document, &Sums::new()).unwrap().len()
}

#[test]
fn biggest_import_is_saved_and_read() {
    let document = added(biggest());
    let dir = tempfile::tempdir().unwrap();
    let (mut store, ..) = open(dir.path());
    let vault = vault_bytes(&document);
    save_all(&mut store, &document);
    assert!(vault < MAX_FILE, "{vault}");
    drop(store);
    assert!(open(dir.path()).1 == document);
}

#[test]
fn many_key_files_still_fit() {
    for count in [0, 1, 50] {
        let vault = vault_bytes(&added(with_keys(count)));
        println!("{count}: {vault}");
        assert!(vault < MAX_FILE, "{count}: {vault}");
    }
}
