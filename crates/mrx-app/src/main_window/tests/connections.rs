//! The tree of servers in the window, for the tests.

use gpui_kit::Role;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _};
use gpui_kit::{MouseButton, Pixels, Point};
use mrx_core::{Command, LoginChange, NodeId, Props, SecretKind};

use super::*;

fn without_mark(label: &str) -> &str {
    label.strip_suffix(", current tab").unwrap_or(label)
}

impl Fixture {
    /// Changes the document without the window.
    pub fn run(&self, command: Command, cx: &mut TestAppContext) -> Option<NodeId> {
        let workspace = self.workspace(cx).expect("the data is not open");
        let created = workspace.update(cx, |workspace, cx| {
            workspace.run(command, LoginChange::Allow, cx)
        });
        cx.run_until_parked();
        self.frame(cx);
        created.unwrap()
    }

    pub fn folder(&self, parent: Option<NodeId>, name: &str, cx: &mut TestAppContext) -> NodeId {
        let name = name.to_owned();
        self.run(Command::AddFolder { parent, name }, cx).unwrap()
    }

    /// The host is the name with ".example".
    pub fn server(&self, parent: Option<NodeId>, name: &str, cx: &mut TestAppContext) -> NodeId {
        let command = Command::AddServer {
            parent,
            name: name.to_owned(),
            host: format!("{name}.example"),
        };
        self.run(command, cx).unwrap()
    }

    pub fn set(&self, id: NodeId, cx: &mut TestAppContext, change: impl FnOnce(&mut Props)) {
        let mut props = self.own(id, cx);
        change(&mut props);
        self.run(Command::SetProps { id, props }, cx);
    }

    pub fn save_password(&self, id: NodeId, password: &str, cx: &mut TestAppContext) {
        let command = Command::SetSecret {
            id,
            kind: SecretKind::Password,
            value: Some(password.into()),
        };
        self.run(command, cx);
    }

    pub fn own(&self, id: NodeId, cx: &mut TestAppContext) -> Props {
        self.document(cx, |document| document.tree.get(id).unwrap().own.clone())
    }

    pub fn document<R>(
        &self,
        cx: &mut TestAppContext,
        read: impl FnOnce(&mrx_core::Document) -> R,
    ) -> R {
        let workspace = self.workspace(cx).expect("the data is not open");
        workspace.read_with(cx, |workspace, _| read(&workspace.document))
    }

    /// The rows of the tree, from top to bottom.
    pub fn rows(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.frame(cx);
        self.window(cx, |window, _| {
            let rows = window.find_all_by_role(Role::TreeItem);
            rows.iter()
                .map(|row| without_mark(row.label().unwrap_or_default()).to_owned())
                .collect()
        })
    }

    /// Which rows say that they are on the screen, from the top. The other helpers leave that out.
    pub fn current_rows(&self, cx: &mut TestAppContext) -> Vec<usize> {
        self.frame(cx);
        self.window(cx, |window, _| {
            let rows = window.find_all_by_role(Role::TreeItem);
            let here = rows.iter().enumerate().filter(|(_, row)| {
                let label = row.label().unwrap_or_default();
                without_mark(label) != label
            });
            let here: Vec<_> = here.map(|(index, _)| index).collect();
            // What is heard can also be seen.
            let lines = window.find_all("here-row");
            let seen = lines.iter().map(|line| line.bounds().center().y);
            let of_rows = here.iter().map(|index| rows[*index].bounds().center().y);
            assert!(seen.eq(of_rows), "{here:?}");
            here
        })
    }

    pub fn has_row(&self, name: &str, cx: &mut TestAppContext) -> bool {
        self.rows(cx).iter().any(|row| row == name)
    }

    /// Where the row is: 0 is its upper edge and 1 the lower one.
    pub fn row_at(&self, name: &str, part: f32, cx: &mut TestAppContext) -> Point<Pixels> {
        self.frame(cx);
        self.window(cx, |window, _| {
            let rows = window.find_all_by_role(Role::TreeItem);
            let row = rows
                .iter()
                .find(|row| row.label().map(without_mark) == Some(name));
            let bounds = row.unwrap_or_else(|| panic!("no row {name}")).bounds();
            gpui_kit::point(bounds.center().x, bounds.top() + bounds.size.height * part)
        })
    }

    pub fn click_at(&self, at: Point<Pixels>, button: MouseButton, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, button, cx);
            window.pointer_up(at, button, cx);
        });
        self.frame(cx);
    }

    pub fn select(&self, name: &str, cx: &mut TestAppContext) {
        let at = self.row_at(name, 0.5, cx);
        self.click_at(at, MouseButton::Left, cx);
    }

    /// Opens the menu of the row and clicks on this command.
    pub fn choose_in_menu(&self, name: &str, command: &str, cx: &mut TestAppContext) {
        let at = self.row_at(name, 0.5, cx);
        self.click_at(at, MouseButton::Right, cx);
        self.choose_item(command, cx);
    }

    /// In the menu that is open.
    pub fn choose_item(&self, command: &str, cx: &mut TestAppContext) {
        let at = self.window(cx, |window, _| {
            let items = window.find_all_by_role(Role::MenuItem);
            let item = items.iter().find(|item| item.label() == Some(command));
            item.unwrap_or_else(|| panic!("no {command}"))
                .bounds()
                .center()
        });
        self.click_at(at, MouseButton::Left, cx);
    }

    /// Room for all properties.
    pub fn make_tall(&self, cx: &mut TestAppContext) {
        cx.simulate_window_resize(self.window, size(px(1480.), px(2000.)));
        self.frame(cx);
    }

    /// How many short messages the window shows.
    pub fn notices(&self, cx: &mut TestAppContext) -> usize {
        crate::clipboard::tests::notices(self.window, cx)
    }

    pub fn double_click_row(&self, name: &str, cx: &mut TestAppContext) {
        let position = self.row_at(name, 0.5, cx);
        let mut visual = gpui_kit::VisualTestContext::from_window(self.window, cx);
        for click_count in [1, 2] {
            visual.simulate_event(gpui_kit::MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            visual.simulate_event(gpui_kit::MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
        }
        self.frame(cx);
    }

    /// How long the passwords in the fields of the properties are.
    pub fn typed_secrets(&self, cx: &mut TestAppContext) -> usize {
        self.main.read_with(cx, |main, cx| {
            main.stage.properties().unwrap().read(cx).typed_secrets(cx)
        })
    }

    pub fn wait_until_saved(&self, cx: &mut TestAppContext) {
        let workspace = self.workspace(cx).unwrap();
        let start = Instant::now();
        while !workspace.read_with(cx, |workspace, _| workspace.is_saved()) {
            assert!(start.elapsed() < Duration::from_secs(20), "not saved");
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
    }

    /// Replaces the text of the field.
    pub fn replace_text(&self, id: &'static str, text: &str, cx: &mut TestAppContext) {
        self.click(id, cx);
        self.press("ctrl-a", cx);
        match text {
            "" => self.press("backspace", cx),
            text => self.window(cx, |window, cx| window.input(text, cx)),
        }
        self.frame(cx);
    }

    /// What a screen reader calls it.
    pub fn label_of(&self, id: &'static str, cx: &mut TestAppContext) -> String {
        self.frame(cx);
        self.window(cx, |window, _| {
            window.find(id).label().unwrap_or_default().to_owned()
        })
    }

    pub fn value_of(&self, id: &'static str, cx: &mut TestAppContext) -> String {
        self.frame(cx);
        self.window(cx, |window, _| {
            window.find(id).value().unwrap_or_default().to_owned()
        })
    }
}
