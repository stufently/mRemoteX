//! A connection to a server with tmux, and the commands over it.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;

use mrx_ssh::{Begin, ExecLimits, ExecOutput, SessionEvent};
use mrx_tmux::create::{self, CreateProblem, Created, NewSession};
use mrx_tmux::end::{self, EndProblem};
use mrx_tmux::poll::{self, Found};
use mrx_tmux::{Mark, Script, SessionKey, Version};
use tokio::sync::{Mutex, MutexGuard};

use super::common::{PATIENCE, TestSession, TrustAll, new_store, password, request};

pub const WITH_PAM: u16 = 2222;
/// Nothing sets the locale there.
pub const WITHOUT_PAM: u16 = 2227;

pub struct Server {
    host: &'static str,
    pub version: Version,
    /// With the letter, which `tmux -V` of Ubuntu can leave out.
    release: &'static str,
    /// All tests are the same user and so have the same tmux.
    turn: Mutex<()>,
}

const fn server(host: &'static str, minor: u32, release: &'static str) -> Server {
    Server {
        host,
        version: Version { major: 3, minor },
        release,
        turn: Mutex::const_new(()),
    }
}

/// The services of tests/fixture/compose.yml.
pub static SERVERS: [Server; 5] = [
    server("tmux-3-0", 0, "3.0a"),
    server("tmux-3-4", 4, "3.4"),
    server("sshd", 6, "3.6a"),
    server("tmux-3-8", 8, "3.8a"),
    // Not released yet: it calls itself "next-3.9".
    server("tmux-next", 9, "3.9"),
];

pub struct Stand {
    pub server: &'static Server,
    pub session: TestSession,
    _turn: MutexGuard<'static, ()>,
}

/// A connection that waits for a program.
pub async fn log_in(host: &str, port: u16, user: &str) -> TestSession {
    let (_file, keys) = new_store();
    let mut request = request(host, port, password());
    request.user = user.to_owned();
    request.begin = Begin::Wait;
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.event().await;
    assert!(matches!(event, SessionEvent::LoggedIn), "{event:?}");
    session
}

pub fn mark() -> Mark {
    Mark::new(RandomState::new().build_hasher().finish().to_be_bytes())
}

impl Stand {
    /// The same without PAM: what a server gives least.
    pub async fn new(server: &'static Server) -> Self {
        Self::with(server, WITHOUT_PAM, "mrx").await
    }

    /// Without a running tmux and without the files of the last test.
    pub async fn with(server: &'static Server, port: u16, user: &str) -> Self {
        let stand = Self {
            _turn: server.turn.lock().await,
            session: log_in(server.host, port, user).await,
            server,
        };
        stand.check_release().await;
        stand.stop_tmux().await;
        stand
            .sh("rm -rf ~/.tmux.conf ~/t /tmp/pwn; mkdir ~/t")
            .await;
        stand
    }

    pub fn host(&self) -> &'static str {
        self.server.host
    }

    pub async fn exec(&self, script: Script) -> ExecOutput {
        let limits = ExecLimits {
            time: PATIENCE,
            bytes: 1024 * 1024,
        };
        let answer = self
            .session
            .handle
            .exec(script.command, script.stdin, limits);
        answer.await.unwrap().unwrap()
    }

    /// Runs a script of the test itself. It must not fail.
    pub async fn sh(&self, script: &str) -> String {
        let script = Script {
            command: "/bin/sh",
            stdin: format!("set -e\n{script}\n").into_bytes(),
        };
        let output = self.exec(script).await;
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status, Some(0), "{}: {stderr}", self.server.host);
        String::from_utf8(output.stdout).unwrap()
    }

    /// Another package of Ubuntu must not change what is tested without a word.
    async fn check_release(&self) {
        let release = self
            .sh(
                "package=$(dpkg-query -W -f '${Version}' tmux 2>/dev/null) || true\n\
                 echo \"${package:-$(tmux -V)}\"",
            )
            .await;
        let release = release
            .trim()
            .trim_start_matches("tmux ")
            .trim_start_matches("next-");
        let release = release.split('-').next().unwrap();
        assert_eq!(release, self.server.release, "{}", self.server.host);
    }

    /// Ends the server of tmux by the process that it names itself.
    pub async fn stop_tmux(&self) {
        self.sh(
            "pid=$(tmux display-message -p '#{pid}' 2>/dev/null) || exit 0\n\
                 kill \"$pid\"\n\
                 while kill -0 \"$pid\" 2>/dev/null; do sleep 0.05; done",
        )
        .await;
    }

    /// The text of a file that a session writes.
    pub async fn file(&self, name: &str) -> String {
        self.sh(&format!(
            "i=0; until [ -s {name} ] || [ $i = 200 ]; do i=$((i+1)); sleep 0.05; done; cat {name}"
        ))
        .await
    }

    pub async fn poll(&self) -> Found {
        self.poll_by("/bin/sh", mark()).await
    }

    pub async fn poll_by(&self, shell: &'static str, mark: Mark) -> Found {
        let mut script = poll::script(&mark);
        script.command = shell;
        let output = self.exec(script).await;
        let found = poll::read(&mark, &output.stdout, &output.stderr);
        found.unwrap_or_else(|problem| panic!("{}: {problem:?}", self.server.host))
    }

    pub async fn names(&self) -> Vec<String> {
        let sessions = self.poll().await.sessions;
        sessions.into_iter().map(|session| session.name).collect()
    }

    pub async fn create(
        &self,
        name: &str,
        folder: &str,
        command: &str,
    ) -> Result<Created, CreateProblem> {
        let new = NewSession {
            name: name.to_owned(),
            folder: folder.to_owned(),
            command: command.to_owned(),
        };
        let mark = mark();
        let output = self.exec(create::script(&new, &mark).unwrap()).await;
        create::read(&mark, &output.stdout, &output.stderr)
    }

    /// Creates a session in the home folder.
    pub async fn created(&self, name: &str, command: &str) -> SessionKey {
        let created = self.create(name, "", command).await;
        let created = created.unwrap_or_else(|problem| panic!("{}: {problem:?}", self.server.host));
        assert!(!created.incomplete, "{}", self.server.host);
        created.key
    }

    pub async fn end(&self, key: &SessionKey) -> Result<(), EndProblem> {
        let mark = mark();
        let output = self.exec(end::script(key, &mark)).await;
        end::read(&mark, &output.stdout, &output.stderr)
    }
}
