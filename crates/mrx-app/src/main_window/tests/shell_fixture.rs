//! The window with shells that the test names.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use mrx_core::{SavedTab, SessionState};
use mrx_local::LocalShell;
use mrx_store::Part;
use tempfile::TempDir;

use super::files::ready;
use super::line::Line;
use super::*;

/// A shell of the computer that runs the tests.
pub fn shell(id: &str, name: &str) -> LocalShell {
    let (program, args) = match std::env::var_os("SystemRoot") {
        Some(windows) => (
            std::path::PathBuf::from(windows).join(r"System32\cmd.exe"),
            vec!["/d".to_owned()],
        ),
        None => ("/bin/sh".into(), Vec::new()),
    };
    LocalShell {
        id: id.into(),
        name: name.into(),
        program,
        args,
    }
}

/// The searches that wait for an answer.
#[derive(Clone, Default)]
pub struct Searches(Rc<RefCell<VecDeque<oneshot::Sender<Vec<LocalShell>>>>>);

impl Searches {
    pub fn answer(&self, shells: Vec<LocalShell>, cx: &mut TestAppContext) {
        let search = self.0.borrow_mut().pop_front().expect("nobody looks");
        search.send(shells).unwrap();
        cx.run_until_parked();
    }

    pub fn count(&self) -> usize {
        self.0.borrow().len()
    }
}

impl Fixture {
    pub async fn with_searches(dir: TempDir, cx: &mut TestAppContext) -> (Self, Searches) {
        let (mut start, end) = fixture::open_folder(dir.path().into());
        let searches = Searches::default();
        let begun = searches.clone();
        start.find_shells = Rc::new(move || {
            let (sender, shells) = oneshot::channel();
            begun.0.borrow_mut().push_back(sender);
            Box::pin(async { shells.await.unwrap_or_default() })
        });
        let fixture = Self::open(dir, (start, end), cx).await;
        fixture.wait_for_an_answer(cx);
        (fixture, searches)
    }

    /// The tabs of the last time.
    pub async fn with_tabs(tabs: Vec<SavedTab>, cx: &mut TestAppContext) -> (Self, Searches) {
        let dir = tempfile::tempdir().unwrap();
        let (mut store, _) = ready(dir.path());
        let session = SessionState {
            active: Some(0),
            tabs,
            ..SessionState::default()
        };
        store.save(Part::Session(session)).unwrap();
        drop(store);
        Self::with_searches(dir, cx).await
    }

    /// A window with this shell in its first tab.
    pub async fn with_shell(shell: LocalShell, cx: &mut TestAppContext) -> Self {
        let (fixture, searches) = Self::with_searches(tempfile::tempdir().unwrap(), cx).await;
        let id = shell.id.clone();
        searches.answer(vec![shell], cx);
        fixture.update(cx, |main, window, cx| main.open_shell(&id, window, cx));
        fixture.frame(cx);
        fixture
    }

    /// Instead of the shell in this tab, which can be typed into.
    pub fn attach_shell(&self, index: usize, cx: &mut TestAppContext) -> Line {
        let line = self.attach(index, cx);
        self.update(cx, |main, _, cx| {
            let tab = main.tabs.iter().nth(index).unwrap();
            tab.view.update(cx, |view, _| view.take_input());
        });
        line
    }

    /// The names in the menu that is open.
    pub fn menu(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.frame(cx);
        self.window(cx, |window, _| {
            let items = window.find_all_by_role(gpui_kit::Role::MenuItem);
            let names = items.iter().filter_map(|item| item.label());
            names.map(str::to_owned).collect()
        })
    }
}
