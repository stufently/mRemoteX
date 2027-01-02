//! A user with a folder of its own on the server, and the tools of one shell.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mrx_agent_setup::find::{self, Found, Place, SetupProblem};
use mrx_agent_setup::write::{self, HookScript, Step, Written};
use mrx_agent_setup::{Goal, Row, rows};
use mrx_core::Agent;
use mrx_ssh::{Begin, ExecLimits, ExecOutput, SessionEvent};
use mrx_tmux::{Mark, Script};

use super::common::{PATIENCE, TestSession, TrustAll, new_store, password, request};

/// The first one has the tools of this Ubuntu, in Rust, the second one those of GNU and the last one
/// those of busybox.
pub const SHELLS: [&str; 3] = ["dash", "bash --posix", "busybox sh"];
const PORT: u16 = 2222;
/// See tests/fixture/Dockerfile.
const GNU: &str = "/opt/gnu:";

/// `agent <name> <version>` puts a program there. The folder has what a shell could take for its own.
const SETUP: &str = r#"rm -rf "$d"; mkdir -p "$d/bb" "$d/fake" "$HOME/.local/bin""#;
const BUSYBOX: &str = r#"busybox --install -s "$d/bb"
rm -f "$d/bb/tmux" "$d/bb/sh" "$d/bb/bash" "$d/bb/busybox""#;
const HELPERS: &str = r#"agent() {
  printf '#!/bin/sh\necho "%s"\n' "$2" >"$HOME/.local/bin/$1"
  chmod 755 "$HOME/.local/bin/$1"
}
"#;

pub struct Stand {
    pub shell: &'static str,
    /// Folders in front of those of the system.
    tools: &'static str,
    /// For a shell: in quotes.
    folder: String,
    session: TestSession,
}

impl Stand {
    pub async fn new(shell: &'static str) -> Self {
        Self::on(shell, PORT, "mrx").await
    }

    /// The settings of an agent that runs count for all homes of its user. So each test with one has a
    /// user of its own: `mrx-fish` or `mrx-tcsh`.
    pub async fn of(shell: &'static str, user: &str) -> Self {
        Self::on(shell, PORT, user).await
    }

    pub async fn on(shell: &'static str, port: u16, user: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let (_file, keys) = new_store();
        let mut request = request("sshd", port, password());
        request.begin = Begin::Wait;
        user.clone_into(&mut request.user);
        let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
        let event = session.event().await;
        assert!(matches!(event, SessionEvent::LoggedIn), "{event:?}");
        let stand = Self {
            shell,
            tools: match shell {
                "busybox sh" => "$d/bb:",
                "bash --posix" => GNU,
                _ => "",
            },
            folder: format!("/home/{user}/set up-{number}"),
            session,
        };
        stand.sh(SETUP).await;
        if shell == "busybox sh" {
            stand.sh(BUSYBOX).await;
        }
        stand
    }

    /// The home of the user, with all that a shell can stumble over.
    pub fn home(&self) -> String {
        format!("{}/it's \"$(touch pwned)\" `x` щ", self.folder)
    }

    fn start(&self) -> String {
        let quoted = |text: &str| text.replace('\'', r"'\''");
        let (d, home) = (quoted(&self.folder), quoted(&self.home()));
        let tools = self.tools;
        format!(
            "d='{d}'; HOME='{home}'; TMUX_TMPDIR=$d; PATH=\"$d/fake:{tools}/usr/bin:/bin\"; \
             export HOME TMUX_TMPDIR PATH\n"
        )
    }

    /// Runs a script of the test itself. It must not fail.
    pub async fn sh(&self, script: &str) -> String {
        let start = self.start();
        let text = format!("{start}{HELPERS}set -e\n{script}\n").into_bytes();
        let output = self.exec("/bin/sh", text).await;
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status, Some(0), "{}: {errors}", self.shell);
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs a script of the program.
    pub async fn run(&self, script: Script) -> ExecOutput {
        assert_eq!(script.command, "/bin/sh");
        let mut text = self.start().into_bytes();
        text.extend_from_slice(&script.stdin);
        self.exec(self.shell, text).await
    }

    /// Runs a script that reads what follows it, after this text. The login shell gets the command of
    /// the program, but with the shell of this stand.
    pub async fn run_with_data(&self, script: Script, first: &str) -> ExecOutput {
        let end = script.stdin.iter().position(|byte| *byte == b'\n').unwrap();
        let (length, rest) = script.stdin.split_at(end);
        let length: usize = str::from_utf8(length).unwrap().parse().unwrap();
        let start = format!("{}{first}\n", self.start());
        let mut text = format!("{}\n{start}", length + start.len()).into_bytes();
        text.extend_from_slice(&rest[1..]);
        assert!(script.command.contains("/bin/sh"));
        let command = script.command.replace("/bin/sh", self.shell);
        self.exec(command.leak(), text).await
    }

    async fn exec(&self, command: &'static str, stdin: Vec<u8>) -> ExecOutput {
        let limits = ExecLimits {
            time: PATIENCE * 10,
            bytes: find::MAX_ANSWER,
        };
        let answer = self.session.handle.exec(command, stdin, limits);
        answer.await.unwrap().unwrap()
    }

    pub async fn try_find(&self, typed: &[Place]) -> Result<Found, SetupProblem> {
        let mark = mark();
        let output = self.run(find::script(typed, &mark)).await;
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(errors, "", "{}", self.shell);
        find::read(&mark, output.stdout.into())
    }

    /// Other tests run agents of the same user at the same time: only what is in this home counts.
    pub async fn find(&self) -> Found {
        self.find_with(&[]).await
    }

    pub async fn find_with(&self, typed: &[Place]) -> Found {
        let mut found = self.try_find(typed).await.unwrap();
        let home = self.home();
        found.agents.retain(|agent| agent.folder.starts_with(&home));
        found
    }

    pub async fn rows(&self, goal: Goal) -> Vec<Row> {
        rows(&self.find().await, goal)
    }

    /// The row of the only folder of an agent.
    pub async fn row(&self, agent: Agent, goal: Goal) -> Row {
        let mut rows = self.rows(goal).await;
        rows.retain(|row| row.agent == agent);
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows.remove(0)
    }

    pub async fn step(&self, agent: Agent, goal: Goal) -> Step {
        let row = self.row(agent, goal).await;
        let shown = format!("{row:?}");
        row.into_step().unwrap_or_else(|| panic!("{shown}"))
    }

    pub async fn write(&self, steps: &[Step], hook: HookScript) -> Vec<Written> {
        self.write_all(steps, hook, &[]).await
    }

    pub async fn write_all(
        &self,
        steps: &[Step],
        hook: HookScript,
        forget: &[Agent],
    ) -> Vec<Written> {
        let mark = mark();
        let output = self.run(write::script(steps, hook, forget, &mark)).await;
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(errors, "", "{}", self.shell);
        let written = write::read(steps, &mark, &output.stdout);
        written.into_iter().map(|(_, written)| written).collect()
    }

    /// Finds, agrees and writes for one agent.
    pub async fn go(&self, agent: Agent, goal: Goal) -> Written {
        let (step, hook) = self.plan(agent, goal).await;
        self.write(&[step], hook).await[0]
    }

    /// What `go` would write.
    pub async fn plan(&self, agent: Agent, goal: Goal) -> (Step, HookScript) {
        let found = self.find().await;
        let mut rows = rows(&found, goal);
        rows.retain(|row| row.agent == agent);
        let mut steps: Vec<_> = rows.into_iter().filter_map(Row::into_step).collect();
        assert_eq!(steps.len(), 1);
        let hook = HookScript::of(&found, &steps, goal);
        (steps.remove(0), hook)
    }
}

pub fn mark() -> Mark {
    Mark::new(RandomState::new().build_hasher().finish().to_be_bytes())
}
