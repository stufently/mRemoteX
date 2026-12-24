use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::Path;

use gpui_kit::component::input::Undo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions, px, size};
use mrx_ssh::{HostId, HostKeyPrompt as _, HostKeyQuestion, SshError};
use tempfile::TempDir;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;

use super::known_keys::KnownKeys;
use super::*;
use crate::host_keys::Notice;
use crate::session_tab::TabState;

struct Fixture {
    window: AnyWindowHandle,
    main: Entity<MainWindow>,
    // Dropped after the window.
    _runtime: Runtime,
    dir: TempDir,
}

impl Fixture {
    async fn new(cx: &mut TestAppContext) -> Self {
        Self::with_store(None, cx).await
    }

    async fn with_store(content: Option<&str>, cx: &mut TestAppContext) -> Self {
        let fixture = Self::open(content, new_runtime(), cx).await;
        fixture.wait_until(cx, |main| !matches!(main.keys, KnownKeys::Loading));
        fixture
    }

    /// Does not wait until the known keys are read.
    async fn open(content: Option<&str>, runtime: Runtime, cx: &mut TestAppContext) -> Self {
        // The sessions run on threads of their own and wake the window from there.
        cx.executor().allow_parking();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known_hosts.json");
        if let Some(content) = content {
            std::fs::write(&path, content).unwrap();
        }
        let handle = runtime.handle().clone();
        let opened = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::terminal_view::init(cx);
            init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| MainWindow::new(handle, Some(path), window, cx))
            })
        });
        let (window, main) = opened.await.unwrap();
        let fixture = Self {
            window,
            main,
            _runtime: runtime,
            dir,
        };
        cx.simulate_window_resize(window, size(px(1200.), px(800.)));
        fixture.frame(cx);
        fixture
    }

    fn update<R>(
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

    fn window<R>(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx.update_window(self.window, |_, window, cx| f(window, cx));
        cx.run_until_parked();
        result.unwrap()
    }

    fn frame(&self, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.render_frame(cx));
    }

    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        self.frame(cx);
        self.window(cx, |window, cx| window.click(id, cx));
    }

    fn press(&self, key: &str, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.press(key, cx));
    }

    fn type_into(&self, id: &'static str, text: &str, cx: &mut TestAppContext) {
        self.click(id, cx);
        self.window(cx, |window, cx| window.input(text, cx));
    }

    fn fill_form(&self, port: u16, cx: &mut TestAppContext) {
        self.type_into("host", "127.0.0.1", cx);
        self.type_into("port", &port.to_string(), cx);
        self.type_into("user", "admin", cx);
        self.type_into("secret", "hunter2", cx);
    }

    fn ask(&self, fingerprint: &str, cx: &mut TestAppContext) -> oneshot::Receiver<bool> {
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

    fn has_dialog(&self, cx: &mut TestAppContext) -> bool {
        self.window(cx, |window, cx| window.has_active_dialog(cx))
    }

    /// Waits for the threads of the runtime.
    fn wait_until(&self, cx: &mut TestAppContext, mut done: impl FnMut(&MainWindow) -> bool) {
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
    fn say_connected(&self, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| {
            for tab in main.tabs.iter_mut() {
                tab.on_event(SessionEvent::Connected, Path::new(""));
            }
        });
    }

    fn report(&self, cx: &mut TestAppContext) -> String {
        self.click("copy-report", cx);
        cx.read_from_clipboard().unwrap().text().unwrap()
    }

    /// Why nothing can connect.
    fn unusable(&self, cx: &TestAppContext) -> Option<String> {
        self.main.read_with(cx, |main, _| match &main.keys {
            KnownKeys::Unusable(reason) => Some(reason.to_string()),
            KnownKeys::Loading | KnownKeys::Ready(_) => None,
        })
    }

    fn reasons(&self, cx: &TestAppContext) -> Vec<String> {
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
        // One thread for reading files, so that a test can keep it busy.
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

/// Files are read only after the sender is used or dropped.
fn block_files(runtime: &Runtime) -> std::sync::mpsc::Sender<()> {
    let (go_on, wait) = std::sync::mpsc::channel();
    runtime.spawn_blocking(move || {
        // A limit, because dropping the runtime waits for this: a failed test must
        // not hang.
        let _ = wait.recv_timeout(Duration::from_secs(30));
    });
    go_on
}

/// A server that accepts connections and says nothing.
fn silent_server() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Waits until the other side closes the connection.
fn wait_for_end(mut connection: TcpStream) {
    let limit = Some(Duration::from_secs(10));
    connection.set_read_timeout(limit).unwrap();
    let mut greeting = Vec::new();
    match connection.read_to_end(&mut greeting) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
        Err(error) => panic!("still open: {error}"),
    }
}

fn no_answer(answer: &mut oneshot::Receiver<bool>) -> bool {
    answer.try_recv() == Err(oneshot::error::TryRecvError::Empty)
}

#[gpui_kit::test]
async fn the_default_answer_to_an_unknown_key_is_no(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for key in ["enter", "space", "escape"] {
        let mut answers = [(); 10].map(|()| fixture.ask("SHA256:A", cx));
        assert!(fixture.has_dialog(cx), "{key}");
        assert!(answers.iter_mut().all(no_answer), "{key}");
        fixture.press(key, cx);
        for answer in &mut answers {
            assert_eq!(answer.try_recv(), Ok(false), "{key}");
        }
        assert!(
            !fixture.has_dialog(cx),
            "{key}: one dialog for ten sessions"
        );
    }
}

#[gpui_kit::test]
async fn trust_counts_for_the_key_on_the_screen(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let mut first = fixture.ask("SHA256:A", cx);
    let mut second = fixture.ask("SHA256:B", cx);
    fixture.click("key-trust", cx);
    assert!(no_answer(&mut first), "too fast to have been read");
    std::thread::sleep(Duration::from_millis(550));
    fixture.click("key-trust", cx);
    assert_eq!(first.try_recv(), Ok(true));
    assert!(fixture.has_dialog(cx));

    // The second click of a double click.
    fixture.click("key-trust", cx);
    assert!(no_answer(&mut second));
    fixture.click("key-refuse", cx);
    assert_eq!(second.try_recv(), Ok(false));
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_question_that_nobody_waits_for_disappears(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let answer = fixture.ask("SHA256:A", cx);
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(fixture.has_dialog(cx));
    drop(answer);
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_changed_key_can_only_be_refused(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.update(cx, |main, window, cx| {
        let host = HostId::new("web-01", 22);
        main.notices
            .changed(host, "SHA256:A".into(), "SHA256:B".into());
        main.show_notice(window, cx);
    });
    fixture.frame(cx);
    let trust = fixture.window(cx, |window, _| window.try_find("key-trust").is_some());
    assert!(!trust);
    fixture.click("key-refuse", cx);
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_session_with_a_changed_key_opens_the_dialog(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    let fail = |error, cx: &mut TestAppContext| {
        fixture.update(cx, |main, window, cx| {
            let id = main.tabs.iter().next().unwrap().id;
            main.on_session_event(id, Some(SessionEvent::Failed(error)), window, cx);
        });
        fixture.frame(cx);
    };
    fail(SshError::HostKeyRejected, cx);
    assert!(!fixture.has_dialog(cx), "another failure is no question");

    let (old, new) = ("SHA256:old".to_owned(), "SHA256:new".to_owned());
    fail(SshError::HostKeyChanged { old, new }, cx);
    assert!(fixture.has_dialog(cx));
    fixture.main.read_with(cx, |main, _| {
        let expected = Notice::Changed {
            host: HostId::new("127.0.0.1", port),
            old: "SHA256:old".into(),
            new: "SHA256:new".into(),
        };
        let (id, notice) = main.notices.first().unwrap();
        assert_eq!(*notice, expected);
        assert_eq!(main.dialog.unwrap().0, id);
    });
    let trust = fixture.window(cx, |window, _| window.try_find("key-trust").is_some());
    assert!(!trust);
    let reasons = fixture.reasons(cx);
    assert!(
        reasons[0].contains("the host key has changed"),
        "{reasons:?}"
    );
    fixture.click("key-refuse", cx);
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_damaged_key_file_is_shown_and_kept(cx: &mut TestAppContext) {
    let fixture = Fixture::with_store(Some("{ damaged"), cx).await;
    let path = fixture.dir.path().join("known_hosts.json");
    let shown = fixture.unusable(cx).unwrap();
    assert!(shown.contains(path.to_str().unwrap()), "{shown}");
    assert!(shown.contains("damaged"), "{shown}");

    fixture.fill_form(22, cx);
    fixture.click("connect", cx);
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ damaged");
}

#[gpui_kit::test]
async fn nothing_connects_before_the_known_keys_are_read(cx: &mut TestAppContext) {
    let runtime = new_runtime();
    let go_on = block_files(&runtime);
    let fixture = Fixture::open(None, runtime, cx).await;
    let (_server, port) = silent_server();
    let look = |cx: &mut TestAppContext| {
        fixture.main.read_with(cx, |main, cx| {
            let secret = main.form.read(cx).secret_len(cx);
            (main.tabs.len(), secret, main.hint().to_string())
        })
    };
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    fixture.click("connect-many", cx);
    let (tabs, secret, hint) = look(cx);
    assert_eq!((tabs, secret), (0, 7), "the form stays as it is");
    let path = fixture.dir.path().join("known_hosts.json");
    assert!(hint.starts_with("Reading the trusted keys"), "{hint}");
    assert!(hint.contains(path.to_str().unwrap()), "{hint}");
    assert_eq!(fixture.unusable(cx), None);

    go_on.send(()).unwrap();
    fixture.wait_until(cx, |main| matches!(main.keys, KnownKeys::Ready(_)));
    assert_eq!(look(cx), (0, 7, strings::START_HINT.to_owned()));
    fixture.click("connect", cx);
    let (tabs, secret, _) = look(cx);
    assert_eq!((tabs, secret), (1, 0));
}

#[test]
fn known_keys_that_were_never_read_are_an_error() {
    let runtime = new_runtime();
    let handle = runtime.handle().clone();
    // It drops the reading, as a panic would.
    runtime.shutdown_background();
    let keys = new_runtime().block_on(KnownKeys::load(handle, "known_hosts.json".into()));
    let KnownKeys::Unusable(reason) = keys else {
        panic!("usable");
    };
    assert!(reason.contains(strings::KNOWN_HOSTS_NOT_READ), "{reason}");
    assert!(reason.ends_with("start mRemoteX again."), "{reason}");
}

#[gpui_kit::test]
async fn the_secret_is_forgotten_after_connecting(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let secret = |cx: &mut TestAppContext| {
        let form = fixture.main.read_with(cx, |main, _| main.form.clone());
        form.read_with(cx, |form, cx| form.secret_len(cx))
    };
    fixture.type_into("secret", "hunter2", cx);
    fixture.click("connect", cx);
    let problem = fixture.main.read_with(cx, |main, _| main.problem.clone());
    assert_eq!(problem.unwrap(), "Enter the host.");
    assert_eq!(secret(cx), 7, "the user may correct the form");

    fixture.type_into("host", "127.0.0.1", cx);
    fixture.type_into("port", &port.to_string(), cx);
    fixture.type_into("user", "admin", cx);
    fixture.press("enter", cx);
    fixture.main.read_with(cx, |main, _| {
        assert_eq!(main.tabs.len(), 1);
        assert!(main.problem.is_none());
    });
    assert_eq!(secret(cx), 0);
    fixture.click("secret", cx);
    fixture.window(cx, |window, cx| window.dispatch_action(Box::new(Undo), cx));
    assert_eq!(secret(cx), 0);

    fixture.type_into("secret", "hunter2", cx);
    assert_eq!(secret(cx), 7);
    fixture.click("connect-many", cx);
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 11);
    assert_eq!(secret(cx), 0);
}

#[gpui_kit::test]
async fn a_failure_is_readable_in_the_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    drop(server);
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    fixture.wait_until(cx, |main| main.tabs.iter().all(SessionTab::is_over));
    let reasons = fixture.reasons(cx);
    assert_eq!(reasons.len(), 10);
    for reason in reasons {
        assert!(reason.starts_with("Not connected: "), "{reason}");
        assert!(!reason.contains("hunter2"));
    }
}

#[gpui_kit::test]
async fn hidden_tabs_follow_the_size_and_closed_tabs_end(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    let connections: Vec<_> = (0..10).map(|_| server.accept().unwrap().0).collect();

    let sizes = |cx: &mut TestAppContext| {
        fixture.frame(cx);
        cx.executor().advance_clock(RESIZE_DELAY * 2);
        cx.run_until_parked();
        fixture.main.read_with(cx, |main, _| {
            let mut sizes: Vec<_> = main.tabs.iter().map(|tab| tab.measure().1).collect();
            assert_eq!(sizes.len(), 10);
            sizes.dedup();
            assert_eq!(sizes, [main.grid]);
            main.grid
        })
    };
    let wide = sizes(cx);
    assert_ne!(wide, FIRST_GRID);
    cx.simulate_window_resize(fixture.window, size(px(700.), px(500.)));
    let narrow = sizes(cx);
    assert!(narrow.cols < wide.cols && narrow.rows < wide.rows);

    // The keyboard reaches the application from the terminal and from the form.
    let active = |cx: &mut TestAppContext| fixture.main.read_with(cx, |main, _| main.tabs.active());
    assert_eq!(active(cx), Some(9));
    fixture.press("ctrl-tab", cx);
    assert_eq!(active(cx), Some(0));
    fixture.click("host", cx);
    fixture.press("ctrl-shift-tab", cx);
    assert_eq!(active(cx), Some(9));

    fixture.update(cx, |main, window, cx| {
        for _ in 0..10 {
            main.close_tab(0, window, cx);
        }
        assert_eq!(main.tabs.active(), None);
    });
    connections.into_iter().for_each(wait_for_end);
}

#[gpui_kit::test]
async fn quitting_ends_the_sessions(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    let (connection, _) = server.accept().unwrap();
    cx.quit();
    wait_for_end(connection);
}

#[gpui_kit::test]
async fn the_report_names_nobody(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    let report = fixture.report(cx);
    assert!(report.contains("Connected tabs: 0\n"), "{report}");
    fixture.say_connected(cx);
    let report = fixture.report(cx);
    let build = format!("\nBuild: {}\n", strings::build());
    assert!(report.contains(&build), "{report}");
    assert!(report.contains("Connected tabs: 1\n"), "{report}");
    assert!(!report.contains("Private Bytes now: none"), "{report}");
    for secret in ["127.0.0.1", "admin", "hunter2"] {
        assert!(!report.contains(secret), "{report}");
    }
}

#[gpui_kit::test]
async fn the_report_does_not_catch_old_sizes_of_hidden_tabs(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    fixture.say_connected(cx);
    fixture.frame(cx);
    cx.executor().advance_clock(RESIZE_DELAY * 2);
    cx.run_until_parked();

    cx.simulate_window_resize(fixture.window, size(px(700.), px(500.)));
    fixture.frame(cx);
    let (cols, hidden) = fixture.main.read_with(cx, |main, _| {
        let hidden = main.tabs.iter().next().unwrap().measure().1;
        (main.grid.cols, hidden.cols)
    });
    assert!(hidden > cols, "the hidden tabs follow later");
    let report = fixture.report(cx);
    for name in ["Narrowest", "Widest"] {
        let line = format!("{name} terminal (columns): {cols}\n");
        assert!(report.contains(&line), "{report}");
    }
}

#[gpui_kit::test]
async fn closing_a_tab_ends_only_its_own_flood(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    fixture.say_connected(cx);
    fixture.update(cx, |main, window, cx| {
        main.start_flood(cx);
        let is_running = |main: &MainWindow| main.flood.as_ref().unwrap().is_running();
        assert!(is_running(main));
        // The flood is in the last tab. This is the one before it.
        main.close_tab(8, window, cx);
        assert!(is_running(main));
        main.close_tab(8, window, cx);
        assert!(!is_running(main));
        assert_eq!(main.tabs.len(), 8);
    });
}
