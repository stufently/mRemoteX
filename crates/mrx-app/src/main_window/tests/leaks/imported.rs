//! A file of mRemoteNG with the password in it, encrypted, open and damaged. The window reads it,
//! cannot save it, and then brings it into a data folder of its own.

use mrx_core::{Document, ImportOptions, LoginChange, NodeId, OriginSource, SecretKind, Tree};
use mrx_import::ConfCons;

use super::super::files::files;
use super::super::import::use_computer;
use super::super::*;
use super::window::{keep, kept_folder, open_folder, texts};
use super::{IMPORTED, SECRET, tell};

const FILE: &str = include_str!("../../../../../mrx-import/tests/data/leak.xml");
/// Of the file. The search finds the beginning of it, too.
const MASTER: &str = "hunter2-Master";
/// Their passwords are in the file. The first server in the folder has only that one.
const GOOD: [&str; 3] = ["Prod", "web-02", "win-01"];
/// Not encrypted, cut, and of two lines.
const DAMAGED: [&str; 3] = ["open", "cut", "lines"];

pub async fn run(cx: &mut TestAppContext) {
    tell_debug();
    let fixture = open_folder(kept_folder(IMPORTED), cx).await;
    fixture.make_tall(cx);
    // Not in the data folder: that one is searched, and this file has the password.
    let home = tempfile::tempdir().unwrap();
    use_computer(home.path(), cx);
    let path = home.path().join("confCons.xml");
    std::fs::write(&path, FILE).unwrap();
    fixture.open_import(OriginSource::MremoteNg, cx);
    fixture.wait_for_import(cx);
    fixture.name_file(&path, cx);
    texts("import password", &fixture, cx);
    fixture.click("import-passwords", cx);
    let shown = unlock(SECRET, &fixture, cx);
    assert!(shown.contains(strings::WRONG_MREMOTENG_PASSWORD));
    let shown = unlock(MASTER, &fixture, cx);
    assert!(shown.contains("With a saved password: 3"));
    assert!(shown.contains("3 connections come without the password"));

    fail_to_save(&fixture, cx);
    fixture.choose("import-submit", cx);
    texts("imported", &fixture, cx);
    fixture.wait_for_import(cx);
    let shown = texts("imported", &fixture, cx);
    assert!(shown.contains("Added: 1 folder, 5 servers"));
    fixture.press("escape", cx);
    fixture.wait_until_saved(cx);
    look_at_all(&fixture, cx);
    fixture.quit(cx);
}

/// What the window shows with this password in the field, while it is tried and after that.
fn unlock(password: &str, fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.type_into("import-password", password, cx);
    texts("import password", fixture, cx);
    fixture.press("enter", cx);
    texts("import password", fixture, cx);
    fixture.wait_for_import(cx);
    texts("import password", fixture, cx)
}

/// The passwords are written by then, but not the tree.
fn fail_to_save(fixture: &Fixture, cx: &mut TestAppContext) {
    let in_the_way = fixture.dir.path().join("connections.json.new");
    std::fs::create_dir(&in_the_way).unwrap();
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    let shown = texts("import not saved", fixture, cx);
    assert!(shown.contains("Nothing was imported, because it cannot be saved: "));
    let workspace = fixture.workspace(cx).unwrap();
    super::window::wait_for("still saving", fixture, cx, |cx| {
        workspace.read_with(cx, |workspace, _| !workspace.is_saving())
    });
    texts("import not saved", fixture, cx);
    let reason = workspace.read_with(cx, |workspace, _| workspace.unsaved().cloned());
    let reason = reason.expect("the old tree was saved");
    tell("import not saved", format!("{reason} {reason:?}"));
    std::fs::remove_dir(in_the_way).unwrap();
    keep(IMPORTED, &files(fixture.dir.path()));
}

/// Also those in folders.
fn all_nodes(tree: &Tree) -> Vec<NodeId> {
    let mut ids = tree.children(None).to_vec();
    let mut next = 0;
    while let Some(&id) = ids.get(next) {
        ids.extend(tree.children(Some(id)));
        next += 1;
    }
    ids
}

/// The passwords have come, and the properties of every node show none.
fn look_at_all(fixture: &Fixture, cx: &mut TestAppContext) {
    let id = |name: &str, cx: &mut TestAppContext| fixture.tree(cx).find(name)[0];
    for (names, is_good) in [(GOOD, true), (DAMAGED, false)] {
        for name in names {
            let id = id(name, cx);
            let saved = fixture.saved_secret(id, SecretKind::Password, cx);
            assert!(saved.is_some() == is_good, "{name}");
            assert!(saved.is_none_or(|saved| saved == SECRET), "{name}");
        }
    }
    // A closed folder hides its servers.
    let ids = all_nodes(&fixture.tree(cx));
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| workspace.set_expanded(ids.clone(), cx));
    let rows = fixture.rows(cx);
    assert_eq!(rows.len(), ids.len());
    for name in ["web-01", "web-02"] {
        assert!(rows.iter().any(|row| row == name), "{name}");
    }
    for row in rows {
        fixture.select(&row, cx);
        let shown = fixture.value_of("prop-name", cx);
        assert!(!shown.is_empty() && row.starts_with(&shown), "{row}");
        texts("imported", fixture, cx);
    }
}

/// What a message or a log could quote.
fn tell_debug() {
    let file = ConfCons::open(FILE.as_bytes()).unwrap();
    let wrong = file.key(Some(&SECRET.into())).err().unwrap();
    let key = file.key(Some(&MASTER.into())).ok().unwrap();
    let mut contents = file.contents(None).ok().unwrap();
    let stopped = contents.read_passwords(&key, &|_, _| false).err().unwrap();
    contents.read_passwords(&key, &|_, _| true).ok().unwrap();
    let options = ImportOptions {
        commands: true,
        fill_passwords: true,
    };
    tell(
        "import password",
        format!(
            "{wrong} {wrong:?} {stopped} {stopped:?} {:?} {:?} {options:?}",
            file.protection(),
            contents.notes
        ),
    );
    let mut document = Document::default();
    let import = std::rc::Rc::new(contents.import);
    let command = mrx_core::Command::Import { import, options };
    let done = document.apply(command, LoginChange::Refuse);
    assert!(done.is_ok(), "the list was refused");
    let ids = all_nodes(&document.tree);
    assert_eq!(ids.len(), 7);
    for node in ids.iter().filter_map(|id| document.tree.get(*id)) {
        let (password, origin) = (node.own.password, node.origin.as_ref());
        let source = origin.map(|origin| origin.source);
        tell(
            "import password",
            format!("{:?} {password:?} {source:?}", node.kind),
        );
    }
}
