//! The window with a data folder of its own.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt as _;
use mrx_store::{NoProtector, OpenError, Opened};
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::alerting::TestSystem;
use super::*;
use crate::saver::{Folder, SaverEnd};

pub struct Fixture {
    pub window: AnyWindowHandle,
    pub main: Entity<MainWindow>,
    pub end: SaverEnd,
    /// Shows the alerts.
    pub system: Rc<TestSystem>,
    // Dropped after the window.
    _runtime: Runtime,
    pub dir: TempDir,
}

/// Opens the folder as the program does.
pub fn open_folder(folder: PathBuf) -> (Start, SaverEnd) {
    let path = folder.clone();
    open_with(folder, move || {
        mrx_store::open(&path, Arc::new(NoProtector))
    })
}

pub fn open_with(
    folder: PathBuf,
    open: impl FnMut() -> Result<Opened, OpenError> + Send + 'static,
) -> (Start, SaverEnd) {
    let (mut start, end) = Start::new(folder.clone(), Folder::new(folder, open)).unwrap();
    // For the tests of these buttons.
    start.load_test = true;
    // Not the shells of the computer that runs the tests.
    start.find_shells = Rc::new(|| Box::pin(std::future::ready(Vec::new())));
    (start, end)
}

impl Fixture {
    pub async fn new(cx: &mut TestAppContext) -> Self {
        Self::with_store(None, cx).await
    }

    /// With this `known_hosts.json`.
    pub async fn with_store(content: Option<&str>, cx: &mut TestAppContext) -> Self {
        let dir = tempfile::tempdir().unwrap();
        if let Some(content) = content {
            std::fs::write(dir.path().join("known_hosts.json"), content).unwrap();
        }
        let opening = open_folder(dir.path().into());
        let fixture = Self::open(dir, opening, cx).await;
        fixture.wait_for_an_answer(cx);
        fixture
    }

    /// Does not wait until the data is read.
    pub async fn open(
        dir: TempDir,
        (mut start, end): (Start, SaverEnd),
        cx: &mut TestAppContext,
    ) -> Self {
        let system = Rc::new(TestSystem::default());
        start.system = system.clone();
        // The sessions run on threads of their own and wake the window from there.
        cx.executor().allow_parking();
        let runtime = new_runtime();
        let handle = runtime.handle().clone();
        let opened = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::alerts::name_program(cx);
            crate::terminal_view::init(cx);
            init(cx);
            crate::tree_view::init(cx);
            crate::double_click::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| MainWindow::new(handle, true, start, window, cx))
            })
        });
        let (window, main) = opened.await.unwrap();
        let fixture = Self {
            window,
            main,
            end,
            system,
            _runtime: runtime,
            dir,
        };
        // The sessions have 1200 of it.
        cx.simulate_window_resize(window, size(px(1480.), px(800.)));
        fixture.frame(cx);
        fixture
    }

    pub fn update<R>(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut MainWindow, &mut Window, &mut Context<MainWindow>) -> R,
    ) -> R {
        let update = |_, window: &mut Window, cx: &mut App| {
            self.main.update(cx, |main, cx| f(main, window, cx))
        };
        let result = cx.update_window(self.window, update).unwrap();
        cx.run_until_parked();
        result
    }

    pub fn window<R>(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let result = cx.update_window(self.window, |_, window, cx| f(window, cx));
        cx.run_until_parked();
        result.unwrap()
    }

    pub fn frame(&self, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.render_frame(cx));
    }

    pub fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        self.frame(cx);
        self.window(cx, |window, cx| window.click(id, cx));
    }

    pub fn press(&self, key: &str, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.press(key, cx));
    }

    pub fn type_into(&self, id: &'static str, text: &str, cx: &mut TestAppContext) {
        self.click(id, cx);
        self.window(cx, |window, cx| window.input(text, cx));
    }

    /// A quick connection to this computer, by this button.
    pub fn quick(&self, button: &'static str, port: u16, cx: &mut TestAppContext) {
        self.type_into("address", &format!("admin@127.0.0.1:{port}"), cx);
        self.click(button, cx);
        self.type_into("quick-secret", "hunter2", cx);
        self.choose("quick-connect", cx);
        self.frame(cx);
    }

    pub fn ask(&self, fingerprint: &str, cx: &mut TestAppContext) -> oneshot::Receiver<bool> {
        let answer = self.update(cx, |main, _, _| {
            main.prompt.ask(HostKeyQuestion {
                host: HostId::new("web-01", 22),
                algorithm: "ssh-ed25519".into(),
                fingerprint: fingerprint.into(),
            })
        });
        self.frame(cx);
        answer
    }

    pub fn has_dialog(&self, cx: &mut TestAppContext) -> bool {
        self.window(cx, |window, cx| window.has_active_dialog(cx))
    }

    /// Waits for the threads of the runtime.
    pub fn wait_until(&self, cx: &mut TestAppContext, mut done: impl FnMut(&MainWindow) -> bool) {
        let start = Instant::now();
        loop {
            cx.run_until_parked();
            if self.main.read_with(cx, |main, _| done(main)) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// As if the servers had started a shell for every tab.
    pub fn say_connected(&self, cx: &mut TestAppContext) {
        self.update(cx, |main, _, cx| {
            for tab in main.tabs.iter_mut() {
                tab.on_event(SessionEvent::Connected, cx);
            }
        });
    }

    pub fn reasons(&self, cx: &TestAppContext) -> Vec<String> {
        self.main.read_with(cx, |main, _| {
            let reasons = main.tabs.iter().filter_map(|tab| match &tab.state {
                TabState::Ended(reason) => Some(reason.to_string()),
                _ => None,
            });
            reasons.collect()
        })
    }
}

fn new_runtime() -> Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}
