//! Back to the sessions after a loss of the network and after the end of the program.

use std::time::{Duration, Instant};

use mrx_core::{Account, Command, Document, LoginChange, SavedSession, SavedTab, SessionState};
use mrx_ssh::{SessionEvent, SshError};
use mrx_store::{session_from_json, session_to_json};
use mrx_tmux::SessionKey;
use mrx_tmux::queue::Queue;
use mrx_tmux::retry::{Decision, Failure, Retry};

use super::client::{attach, shown};
use super::common::TestSession;
use super::common::relay::Relay;
use super::stand::{SERVERS, Stand, WITHOUT_PAM, log_in};

const SESSIONS: usize = 5;

fn key(session: &SavedSession) -> SessionKey {
    SessionKey {
        server_pid: session.pid,
        server_start: session.start,
        id: session.id,
        created: session.created,
    }
}

/// What the window keeps for each tab. Its number in the queue is its place here.
struct Tab {
    session: SavedSession,
    retry: Retry,
    line: Option<(TestSession, Relay)>,
}

struct Tabs {
    tabs: Vec<Tab>,
    queue: Queue<usize, Account>,
}

impl Tabs {
    fn of(state: &SessionState) -> Self {
        let sessions = state.tabs.iter().map(|tab| match tab {
            SavedTab::Tmux { session, .. } => session.clone(),
            _ => panic!("another tab"),
        });
        let tabs = sessions.map(|session| Tab {
            session,
            retry: Retry::default(),
            line: None,
        });
        Self {
            tabs: tabs.collect(),
            queue: Queue::default(),
        }
    }

    fn want(&mut self, index: usize) {
        let session = &self.tabs[index].session;
        let account = Account {
            host: session.host.clone(),
            port: session.port,
            user: session.user.clone(),
        };
        self.queue.want(index, account);
    }

    /// Connects all that wait. Each client must be in the session of its tab.
    async fn connect(&mut self, stand: &Stand, now: Instant) {
        let mut done = Vec::new();
        loop {
            let next = self.queue.start();
            let [index] = next[..] else {
                assert!(next.is_empty(), "two logins to one server");
                break;
            };
            let tab = &mut self.tabs[index];
            let relay = Relay::start(WITHOUT_PAM).await;
            let mut line = log_in("127.0.0.1", relay.port, &tab.session.user).await;
            self.queue.logged_in(index);
            tab.retry.connected(now);
            let key = key(&tab.session);
            let pid = attach(&mut line, &key, None, &stand.server.version).await;
            tab.line = Some((line, relay));
            done.push(index);
            // The client says its process a moment before it is in the session.
            let start = Instant::now();
            loop {
                let clients = shown(&stand.poll().await).unwrap();
                if clients.contains(&(pid, key.id)) {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(20), "no client");
            }
        }
        assert_eq!(done, Vec::from_iter(0..SESSIONS), "in their order");
    }
}

/// The programs in all sessions.
async fn programs(stand: &Stand) -> String {
    let format = "#{session_id} #{session_created} #{pane_pid} #{pane_current_command}";
    let panes = stand.sh(&format!("tmux list-panes -a -F '{format}'")).await;
    assert_eq!(panes.lines().count(), SESSIONS, "{panes}");
    panes
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn five_sessions_come_back_with_their_programs() {
    // The relay leads there.
    let stand = Stand::new(&SERVERS[2]).await;
    let mut document = Document::default();
    let command = Command::AddServer {
        parent: None,
        name: "sshd".into(),
        host: "sshd".into(),
    };
    let server = document.apply(command, LoginChange::Refuse).unwrap();
    let mut state = SessionState::default();
    for number in 0..SESSIONS {
        let name = format!("work-{number}");
        // As its own program: a shell would still have to start it.
        let key = stand.created(&name, "exec sleep 1000").await;
        let session = SavedSession {
            pid: key.server_pid,
            start: key.server_start,
            id: key.id,
            created: key.created,
            name,
            host: "sshd".into(),
            port: WITHOUT_PAM,
            user: "mrx".into(),
        };
        let server = server.unwrap();
        state.tabs.push(SavedTab::Tmux { server, session });
    }
    let start = Instant::now();
    let before = loop {
        let programs = programs(&stand).await;
        if programs.lines().all(|line| line.ends_with(" sleep")) {
            break programs;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{programs}");
    };

    let now = Instant::now();
    let mut tabs = Tabs::of(&state);
    (0..SESSIONS).for_each(|index| tabs.want(index));
    tabs.connect(&stand, now).await;

    // The network goes, for all at once.
    for tab in &tabs.tabs {
        tab.line.as_ref().unwrap().1.cut();
    }
    let mut later = now;
    for index in 0..SESSIONS {
        let (mut line, _) = tabs.tabs[index].line.take().unwrap();
        let event = line.event().await;
        let is_lost = matches!(event, SessionEvent::Failed(SshError::ConnectionLost));
        assert!(is_lost, "{event:?}");
        assert!(tabs.queue.failed(index, Failure::Network).is_empty());
        assert!(tabs.queue.start().is_empty(), "before the pause");
        let next = tabs.tabs[index].retry.failed(Failure::Network, now);
        let Decision::At(then) = next else {
            panic!("no other try");
        };
        later = later.max(then);
    }
    assert_eq!(later - now, Duration::from_secs(1));
    (0..SESSIONS).for_each(|index| tabs.want(index));
    tabs.connect(&stand, later).await;
    assert_eq!(programs(&stand).await, before);

    // The program ends, and the next one knows only what is in the file.
    drop(tabs);
    let json = session_to_json(&state).unwrap();
    drop(state);
    let mut tabs = Tabs::of(&session_from_json(&json).unwrap());
    (0..SESSIONS).for_each(|index| tabs.want(index));
    tabs.connect(&stand, now).await;
    assert_eq!(programs(&stand).await, before);
    drop(tabs);
    stand.stop_tmux().await;
}
