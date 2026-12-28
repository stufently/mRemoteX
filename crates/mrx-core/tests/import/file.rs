//! Lists as they come out of a file, and an import with all the checks that always hold.

use std::collections::BTreeSet;
use std::rc::Rc;

use mrx_core::{
    AuthKind, Command, Document, Expect, ExpectedLogin, ExpectedPassword, Import, ImportNode,
    ImportOptions, ImportPlan, NodeKind, Origin, OriginSource, Props, Protocol, SecretSource, Tree,
};
use secrecy::SecretString;

use crate::common::run;
use crate::look::nodes;

pub const PLAIN: ImportOptions = ImportOptions {
    commands: false,
    fill_passwords: false,
};
pub const COMMANDS: ImportOptions = ImportOptions {
    commands: true,
    fill_passwords: false,
};
pub const FILL: ImportOptions = ImportOptions {
    commands: false,
    fill_passwords: true,
};

pub fn origin(key: &str) -> Origin {
    Origin {
        source: OriginSource::MremoteNg,
        key: key.to_owned(),
    }
}

/// The key is also the name.
pub fn dir(key: &str, parent: Option<&str>) -> ImportNode {
    ImportNode {
        origin: origin(key),
        parent: parent.map(origin),
        name: key.to_owned(),
        description: String::new(),
        kind: NodeKind::Folder,
        own: Props::default(),
        password: None,
        expects: None,
    }
}

/// Inherits nothing and has no password: root on port 22.
pub fn web(key: &str, parent: Option<&str>) -> ImportNode {
    ImportNode {
        kind: NodeKind::Server {
            protocol: Protocol::Ssh,
            host: format!("{key}.example"),
        },
        own: Props {
            port: Some(22),
            user: Some("root".to_owned()),
            password: Some(SecretSource::Ask),
            ..Props::default()
        },
        expects: Some(ExpectedLogin {
            port: Expect::Exactly(22),
            user: Expect::Exactly(Some("root".to_owned())),
            command: None,
            password: ExpectedPassword::Ask,
        }),
        ..dir(key, parent)
    }
}

/// As `web`, with its own password.
pub fn web_with(key: &str, parent: Option<&str>, password: &str) -> ImportNode {
    let mut node = web(key, parent);
    node.own.auth = Some(AuthKind::Password);
    node.own.password = None;
    node.password = Some(SecretString::from(password));
    expected(&mut node).password = ExpectedPassword::Own;
    node
}

/// A folder with admin on port 2222 and a password.
pub fn prod(password: Option<&str>) -> ImportNode {
    let mut node = dir("prod", None);
    node.own.port = Some(2222);
    node.own.user = Some("admin".to_owned());
    node.own.password = password.is_none().then_some(SecretSource::Ask);
    node.password = password.map(SecretString::from);
    node
}

/// Has all from `prod`.
pub fn heir(key: &str, parent: &str) -> ImportNode {
    let mut node = web(key, Some(parent));
    node.own = Props {
        auth: Some(AuthKind::Password),
        ..Props::default()
    };
    node.expects = Some(ExpectedLogin {
        port: Expect::Exactly(2222),
        user: Expect::Exactly(Some("admin".to_owned())),
        command: None,
        password: ExpectedPassword::Folder(origin("prod")),
    });
    node
}

pub fn rdp(mut node: ImportNode) -> ImportNode {
    node.kind = NodeKind::Foreign {
        protocol: "RDP".to_owned(),
        host: "192.0.2.30".to_owned(),
    };
    node
}

pub fn expected(node: &mut ImportNode) -> &mut ExpectedLogin {
    node.expects.as_mut().unwrap()
}

pub fn list(nodes: Vec<ImportNode>) -> Import {
    Import {
        nodes,
        skip_empty_folders: false,
    }
}

/// Imports and checks the plan, the tree and the logins of all that was there.
pub fn import(doc: &mut Document, options: ImportOptions, import: Import) -> ImportPlan {
    let before = doc.clone();
    let plan = doc.plan_import(&import, options).ok().unwrap();
    assert!(before == *doc);
    let import = Rc::new(import);
    assert!(run(doc, Command::Import { import, options }).is_none());

    assert!(Tree::from_nodes(nodes(&doc.tree, None)) == Ok(doc.tree.clone()));
    let mut done = ImportPlan {
        known: plan.known,
        too_deep: plan.too_deep.clone(),
        foreign_password: plan.foreign_password.clone(),
        commands: plan.commands,
        known_commands: plan.known_commands,
        ..ImportPlan::default()
    };
    for node in nodes(&doc.tree, None) {
        let has_password = matches!(node.own.password, Some(SecretSource::Saved(_)));
        if let Some(old) = before.tree.get(node.id) {
            if *old == node {
                assert!(before.tree.resolve(node.id) == doc.tree.resolve(node.id));
            } else {
                // Only the password, and that the server uses it.
                assert!(has_password);
                let mut same = old.clone();
                same.own.password = node.own.password;
                if matches!(old.kind, NodeKind::Server { .. }) {
                    same.own.auth = Some(AuthKind::Password);
                }
                assert!(same == node);
                done.filled += 1;
            }
            continue;
        }
        done.passwords += usize::from(has_password);
        match node.kind {
            NodeKind::Folder => done.folders += 1,
            NodeKind::Server { .. } => {
                done.servers += 1;
                if doc.tree.resolve(node.id).unwrap().user.value.is_none() {
                    done.no_user.extend(node.origin);
                }
            }
            NodeKind::Foreign { protocol, .. } => *done.foreign.entry(protocol).or_default() += 1,
        }
    }
    // The list has another order than the tree.
    let sorted = |origins: &[Origin]| BTreeSet::from_iter(origins.iter().cloned());
    assert!(sorted(&plan.no_user) == sorted(&done.no_user));
    done.no_user.clone_from(&plan.no_user);
    assert!(plan == done, "the plan is not what the command did");
    assert_eq!(plan.changes_anything(), before != *doc);
    plan
}
