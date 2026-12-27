//! What holds for every file that can be read: the tree takes the list as it is.

use std::collections::BTreeMap;
use std::rc::Rc;

use mrx_core::{
    AuthKind, Command, Document, ExpectedPassword, Import, ImportNode, ImportOptions, ImportPlan,
    LoginChange, Node, NodeKind, Origin, Props, Secret,
};
use mrx_import::{ConfCons, Contents, FileKey, NoteKind};
use secrecy::{ExposeSecret, SecretString};

use crate::sample::{Item, xml};

pub fn read_bytes(file: &[u8]) -> Contents {
    let file = ConfCons::open(file).ok().unwrap();
    file.contents(None).ok().unwrap()
}

pub fn read(xml: &str) -> Contents {
    read_with(&ConfCons::open(xml.as_bytes()).ok().unwrap(), None)
}

pub fn read_with(file: &ConfCons, key: Option<&FileKey>) -> Contents {
    let list = || file.contents(key).ok().unwrap();
    for commands in [false, true] {
        is_taken_as_it_is(list(), commands);
        let mut with_passwords = list();
        give_passwords(&mut with_passwords);
        is_taken_as_it_is(with_passwords, commands);
    }
    passwords_leave_no_trace(list());
    passwords_can_come_later(list(), list());
    list()
}

pub fn contents(items: &[Item]) -> Contents {
    read(&xml(items))
}

/// Every password that the file has, as if it was decrypted.
pub fn give_passwords(contents: &mut Contents) {
    let values = contents.passwords.clone().into_iter();
    let values = values.map(|(number, _)| (number, SecretString::from(password_of(number))));
    assert!(contents.set_passwords(values).is_empty());
}

fn password_of(number: usize) -> String {
    format!("Test-{number}")
}

pub fn import(doc: &mut Document, import: Import, commands: bool) -> ImportPlan {
    let options = ImportOptions {
        commands,
        fill_passwords: true,
    };
    let plan = doc.plan_import(&import, options).ok().unwrap();
    let import = Rc::new(import);
    let command = Command::Import { import, options };
    doc.apply(command, LoginChange::Refuse).unwrap();
    plan
}

/// Of all nodes that were imported.
pub fn nodes(doc: &Document) -> BTreeMap<Origin, &Node> {
    let mut nodes = BTreeMap::new();
    let mut open = doc.tree.children(None).to_vec();
    while let Some(id) = open.pop() {
        open.extend(doc.tree.children(Some(id)));
        let node = doc.tree.get(id).unwrap();
        nodes.extend(node.origin.clone().map(|origin| (origin, node)));
    }
    nodes
}

fn is_taken_as_it_is(contents: Contents, commands: bool) {
    let wanted: Vec<_> = contents.import.nodes.iter().map(copy).collect();
    let mut doc = Document::default();
    let plan = import(&mut doc, contents.import, commands);
    assert!(plan.foreign_password.is_empty());
    let nodes = nodes(&doc);
    assert_eq!(nodes.len() + plan.too_deep.len(), wanted.len());
    for want in &wanted {
        let Some(node) = nodes.get(&want.origin) else {
            assert!(plan.too_deep.contains(&want.origin));
            continue;
        };
        assert!(node.name == want.name && node.description == want.description);
        assert!(node.kind == want.kind);
        // The program had nothing to correct.
        let mut own = node.own.clone();
        own.password = want.own.password;
        own.auth = want.own.auth;
        let mut wanted_own = want.own.clone();
        wanted_own.login_command = wanted_own.login_command.filter(|_| commands);
        assert!(own == wanted_own);
        uses_a_password_that_is_there(&doc, node, want);
    }
}

fn uses_a_password_that_is_there(doc: &Document, node: &Node, want: &ImportNode) {
    let now = doc.tree.resolve(node.id).unwrap();
    let has_password = now.password.value != Secret::Ask;
    if let Some(expects) = &want.expects {
        assert!(!has_password || expects.password != ExpectedPassword::Ask);
        let is_server = matches!(node.kind, NodeKind::Server { .. });
        let auth = (has_password && is_server).then_some(AuthKind::Password);
        assert_eq!(node.own.auth, auth);
    }
}

fn passwords_leave_no_trace(mut contents: Contents) {
    let before: Vec<Props> = owns(&contents);
    give_passwords(&mut contents);
    contents.forget_passwords();
    assert!(before == owns(&contents));
    let mut nodes = contents.import.nodes.iter();
    assert!(nodes.all(|node| node.password.is_none()));
}

fn owns(contents: &Contents) -> Vec<Props> {
    let nodes = contents.import.nodes.iter();
    nodes.map(|node| node.own.clone()).collect()
}

/// The second import adds nothing, and nobody loses a password of its folder.
fn passwords_can_come_later(first: Contents, mut second: Contents) {
    let mut doc = Document::default();
    let count = first.import.nodes.len();
    let deep = import(&mut doc, first.import, true).too_deep.len();
    give_passwords(&mut second);
    let plan = import(&mut doc, second.import, true);
    assert_eq!((plan.known, plan.too_deep.len()), (count - deep, deep));
    assert_eq!(plan.folders + plan.servers + plan.foreign.len(), 0);
    assert!(plan.foreign_password.is_empty());
}

fn copy(node: &ImportNode) -> ImportNode {
    let expects = node.expects.as_ref();
    ImportNode {
        origin: node.origin.clone(),
        parent: node.parent.clone(),
        name: node.name.clone(),
        description: node.description.clone(),
        kind: node.kind.clone(),
        own: node.own.clone(),
        password: node.password.clone(),
        expects: expects.map(|expects| mrx_core::ExpectedLogin {
            port: expects.port.clone(),
            user: expects.user.clone(),
            command: expects.command.clone(),
            password: expects.password.clone(),
        }),
    }
}

/// By name.
pub fn node<'a>(contents: &'a Contents, name: &str) -> &'a ImportNode {
    let mut nodes = contents.import.nodes.iter();
    nodes.find(|node| node.name == name).unwrap()
}

/// The names under a note. None: there is no such note.
pub fn noted(contents: &Contents, kind: NoteKind) -> Option<Vec<&str>> {
    let note = contents.notes.iter().find(|note| note.kind == kind)?;
    Some(note.names.iter().map(String::as_str).collect())
}

/// Port, user, command and password of a server after an import with everything. The
/// password is the name of the node that it belongs to.
pub fn login(items: &[Item], name: &str) -> (u16, String, String, Option<String>) {
    let mut contents = contents(items);
    give_passwords(&mut contents);
    let list = &contents.import.nodes;
    let names: Vec<_> = list.iter().map(|node| node.name.clone()).collect();
    let mut doc = Document::default();
    import(&mut doc, contents.import, true);
    let nodes = nodes(&doc);
    let node = nodes.values().find(|node| node.name == name).unwrap();
    let now = doc.tree.resolve(node.id).unwrap();
    let password = match now.password.value {
        Secret::Ask => None,
        Secret::Saved(id) => {
            let value = doc.secrets.get(id).unwrap().expose_secret().to_owned();
            let owner = (0..names.len()).find(|&number| password_of(number) == value);
            Some(names[owner.unwrap()].clone())
        }
    };
    let user = now.user.value.unwrap_or_default();
    let command = now.login_command.value.unwrap_or_default();
    (now.port.value, user, command, password)
}
