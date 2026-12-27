use std::path::PathBuf;

use mrx_core::{Command, LoginChange, Props, SecretKind, Tree};
use secrecy::ExposeSecret as _;

use super::*;

const SIZE: PtySize = PtySize { cols: 90, rows: 30 };

/// A server in a folder that has all its settings.
struct Data {
    document: Document,
    folder: NodeId,
    server: NodeId,
}

impl Data {
    fn new() -> Self {
        let mut document = Document::default();
        let mut run = |command| {
            let done = document.apply(command, LoginChange::Allow);
            done.unwrap()
        };
        let name = "EU".to_owned();
        let folder = run(Command::AddFolder { parent: None, name }).unwrap();
        let server = run(Command::AddServer {
            parent: Some(folder),
            name: "web-01".into(),
            host: "web-01.example".into(),
        });
        let server = server.unwrap();
        let mut data = Self {
            document,
            folder,
            server,
        };
        data.set(folder, |own| {
            (own.port, own.user) = (Some(2200), Some("admin".into()));
            own.keepalive_secs = Some(7);
        });
        data
    }

    fn apply(&mut self, command: Command) {
        let done = self.document.apply(command, LoginChange::Allow);
        done.unwrap();
    }

    fn set(&mut self, id: NodeId, change: impl FnOnce(&mut Props)) {
        let mut props = self.document.tree.get(id).unwrap().own.clone();
        change(&mut props);
        self.apply(Command::SetProps { id, props });
    }

    fn save(&mut self, kind: SecretKind, value: &str) {
        let (id, value) = (self.folder, Some(value.into()));
        self.apply(Command::SetSecret { id, kind, value });
    }

    fn request(&self) -> Result<ConnectRequest, ConnectProblem> {
        request_for(&self.document, self.server, SIZE)
    }
}

#[test]
fn request_takes_inherited_values() {
    let mut data = Data::new();
    data.save(SecretKind::Password, "s3cret");
    let request = data.request().unwrap();
    assert_eq!(request.host, "web-01.example");
    assert_eq!((request.port, &*request.user), (2200, "admin"));
    assert_eq!(request.keepalive, Some(Duration::from_secs(7)));
    assert!(request.size == SIZE);
    let AuthMethod::Password(Some(password)) = &request.auth else {
        panic!("no password");
    };
    assert_eq!(password.expose_secret(), "s3cret");

    data.set(data.folder, |own| {
        own.auth = Some(AuthKind::KeyFile);
        own.key_files = Some(vec!["id_ed25519".into()]);
        own.keepalive_secs = Some(0);
    });
    data.save(SecretKind::Passphrase, "phrase");
    let request = data.request().unwrap();
    assert_eq!(request.keepalive, None);
    let AuthMethod::KeyFiles {
        paths,
        passphrase: Some(passphrase),
    } = &request.auth
    else {
        panic!("no key with its passphrase");
    };
    assert_eq!(*paths, [PathBuf::from("id_ed25519")]);
    assert_eq!(passphrase.expose_secret(), "phrase");
}

/// Such a file was edited by somebody, or its passwords belong to another account.
#[test]
fn a_password_that_is_lost_is_asked_for() {
    let mut data = Data::new();
    data.save(SecretKind::Password, "s3cret");
    data.document.secrets = Default::default();
    let auth = data.request().unwrap().auth;
    assert!(matches!(auth, AuthMethod::Password(None)));
}

#[test]
fn a_request_that_cannot_work_is_not_made() {
    let problem = |data: &Data| data.request().err();
    let mut data = Data::new();
    data.set(data.folder, |own| own.auth = Some(AuthKind::KeyFile));
    assert_eq!(problem(&data), Some(ConnectProblem::NoKeyFile));
    data.set(data.folder, |own| (own.auth, own.user) = (None, None));
    assert_eq!(problem(&data), Some(ConnectProblem::NoUser));
    let folder = request_for(&data.document, data.folder, SIZE);
    assert_eq!(folder.err(), Some(ConnectProblem::Gone));
    data.apply(Command::Remove { id: data.server });
    assert_eq!(problem(&data), Some(ConnectProblem::Gone));
}

/// It is in the tree, but this program has no way to open it.
#[test]
fn a_foreign_connection_is_no_server() {
    let mut data = Data::new();
    let mut node = data.document.tree.get(data.server).unwrap().clone();
    node.parent = None;
    node.kind = NodeKind::Foreign {
        protocol: "RDP".into(),
        host: "192.0.2.30".into(),
    };
    data.document.tree = Tree::from_nodes([node]).unwrap();
    assert_eq!(data.request().err(), Some(ConnectProblem::Gone));
    assert!(Target::of(&data.document, data.server).is_none());
    assert!(server_origin(&data.document, data.server).is_none());
}
