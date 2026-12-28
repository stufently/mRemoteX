//! Connections of another program: grey rows that nothing here opens.

mod caption;
mod changes;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _};
use gpui_kit::{MouseButton, Role};
use mrx_core::{Command, NodeId, NodeKind, SavedTab, SessionState, Tree};
use mrx_store::Part;

use super::super::stage::Stage;
use super::files::{ready, save_tree};
use super::line::has_connection;
use super::*;

/// As a screen reader names the row of "win-01".
pub const ROW: &str = "win-01, RDP, cannot be opened";

/// The same tree, where this server needs another program.
pub fn with_foreign(tree: &Tree, id: NodeId, protocol: &str, host: &str) -> Tree {
    let mut ids = tree.children(None).to_vec();
    let mut next = 0;
    while let Some(&id) = ids.get(next) {
        ids.extend(tree.children(Some(id)));
        next += 1;
    }
    let nodes = ids.into_iter().map(|other| {
        let mut node = tree.get(other).unwrap().clone();
        if other == id {
            let (protocol, host) = (protocol.to_owned(), host.to_owned());
            node.kind = NodeKind::Foreign { protocol, host };
        }
        node
    });
    Tree::from_nodes(nodes).unwrap()
}

impl Fixture {
    /// Only an import adds such a node, and there is no command to make one of a server.
    pub fn foreign(&self, parent: Option<NodeId>, name: &str, cx: &mut TestAppContext) -> NodeId {
        let id = self.server(parent, name, cx);
        self.replace_tree(cx, |tree| with_foreign(tree, id, "RDP", "192.0.2.30"));
        id
    }

    pub fn replace_tree(&self, cx: &mut TestAppContext, new: impl FnOnce(&Tree) -> Tree) {
        let workspace = self.workspace(cx).expect("the data is not open");
        workspace.update(cx, |workspace, cx| {
            workspace.document.tree = new(&workspace.document.tree);
            cx.notify();
        });
        cx.run_until_parked();
        self.frame(cx);
    }

    /// The commands in the menu of the row. The menu is closed again.
    pub fn menu_of(&self, name: &str, cx: &mut TestAppContext) -> Vec<String> {
        let at = self.row_at(name, 0.5, cx);
        self.window(cx, |window, cx| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Right, cx);
            window.pointer_up(at, MouseButton::Right, cx);
        });
        self.frame(cx);
        let items = self.window(cx, |window, _| {
            let items = window.find_all_by_role(Role::MenuItem);
            let labels = items.iter().filter_map(|item| item.label());
            labels.map(str::to_owned).collect()
        });
        self.press("escape", cx);
        items
    }

    fn opens_nothing(&self, how: &str, cx: &mut TestAppContext) {
        assert!(!self.has_dialog(cx), "{how}");
        self.main.read_with(cx, |main, _| {
            assert_eq!(main.tabs.len(), 0, "{how}");
            assert!(main.problem.is_none(), "{how}");
        });
    }
}

#[gpui_kit::test]
async fn foreign_row_hides_no_character(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "web-01", cx);
    let id = fixture.foreign(None, "win-01", cx);
    // Both come from a file of somebody else.
    let name = "win\u{202e}".to_owned();
    fixture.run(Command::Rename { id, name }, cx);
    fixture.replace_tree(cx, |tree| with_foreign(tree, id, "R\u{202e}DP", ""));
    let row = "win\u{fffd}, R\u{fffd}DP, cannot be opened";
    assert_eq!(fixture.rows(cx), ["web-01", row]);
}

#[gpui_kit::test]
async fn foreign_row_is_grey_and_says_its_type(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let web = fixture.server(None, "web-01", cx);
    let win = fixture.foreign(None, "win-01", cx);
    assert_eq!(fixture.rows(cx), ["web-01", ROW]);
    let row = fixture.row_at(ROW, 0.5, cx);
    let captions = fixture.window(cx, |window, _| window.find_all("caption"));
    assert_eq!(captions.len(), 1, "a server has none");
    let bounds = captions[0].bounds();
    let is_in_row = bounds.top() < row.y && row.y < bounds.bottom();
    assert!(captions[0].visible() && is_in_row);
    let look = |id, cx: &mut TestAppContext| {
        fixture.main.read_with(cx, |main, cx| match &main.stage {
            Stage::Open { side, .. } => side.tree.read(cx).look(id, false, cx).unwrap(),
            Stage::Starting(_) => panic!("the data is not open"),
        })
    };
    let grey = fixture.window(cx, |_, cx| cx.theme().muted_foreground);
    let (web, win) = (look(web, cx), look(win, cx));
    assert_eq!((web.color, web.caption), (None, None));
    assert_eq!(win.color, Some(grey));
    assert_eq!(
        (&*win.name, win.caption.as_deref()),
        ("win-01", Some("RDP"))
    );
}

#[gpui_kit::test]
async fn foreign_row_does_not_open(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "win-01", port, cx);
    fixture.replace_tree(cx, |tree| with_foreign(tree, id, "RDP", "127.0.0.1"));

    fixture.double_click_row(ROW, cx);
    fixture.opens_nothing("a double click", cx);
    fixture.press("enter", cx);
    fixture.opens_nothing("enter", cx);
    // Enter in the search only selects, and then it is Enter in the tree.
    fixture.type_into("tree-search", "win", cx);
    for _ in 0..2 {
        fixture.press("enter", cx);
        fixture.opens_nothing("enter after a search", cx);
    }
    fixture.replace_text("tree-search", "", cx);
    // There is no way to select more than one row.
    fixture.select(ROW, cx);
    for key in ["ctrl-a", "shift-down", "ctrl-enter", "shift-enter", "space"] {
        fixture.press(key, cx);
        fixture.opens_nothing(key, cx);
    }

    let commands = [strings::RENAME, strings::DUPLICATE, strings::DELETE];
    assert_eq!(fixture.menu_of(ROW, cx), commands);
    fixture.choose_in_menu(ROW, strings::DUPLICATE, cx);
    let copy = "win-01 (copy), RDP, cannot be opened";
    assert_eq!(fixture.rows(cx), [ROW, copy]);
    fixture.double_click_row(copy, cx);
    fixture.press("enter", cx);
    fixture.opens_nothing("a copy", cx);

    // The window refuses too, whoever asks.
    fixture.update(cx, |main, window, cx| main.open_server(id, window, cx));
    assert_eq!(fixture.tabs(cx), 0);
    assert!(!has_connection(&server));
}

/// The file can say so if somebody has edited it.
#[gpui_kit::test]
async fn a_tab_of_a_foreign_connection_is_not_restored(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, mut document) = ready(dir.path());
    let [web, win] = ["web-01", "win-01"].map(|name| {
        let command = files::add_server(name, "127.0.0.1");
        let added = document.apply(command, mrx_core::LoginChange::Allow);
        added.unwrap().unwrap()
    });
    document.tree = with_foreign(&document.tree, win, "RDP", "127.0.0.1");
    save_tree(&mut store, &document);
    let session = SessionState {
        tabs: [win, web].map(SavedTab::Server).into(),
        active: Some(0),
        ..SessionState::default()
    };
    store.save(Part::Session(session)).unwrap();
    drop(store);
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.rows(cx), ["web-01", ROW]);
    assert_eq!(fixture.titles(cx), ["web-01"]);
}
