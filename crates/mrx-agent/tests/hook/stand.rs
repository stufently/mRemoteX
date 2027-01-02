//! A pane for each agent, where a program with its name runs the hooks as the agent does: as
//! children without a terminal.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mrx_agent::hook::script;
use mrx_core::Agent;
use mrx_ssh::{Begin, ExecLimits, SessionEvent};

use super::common::{PATIENCE, TestSession, TrustAll, new_store, password, request};

pub const AGENTS: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];
/// tmux 3.0a, 3.4, 3.6a, 3.8b and the one after it, see tests/fixture/compose.yml.
pub const SERVERS: [&str; 5] = ["tmux-3-0", "tmux-3-4", "sshd", "tmux-3-8", "tmux-next"];
/// Each has other tools: those of the server, of GNU and of busybox, see `Stand::hook`.
pub const SHELLS: [&str; 3] = ["dash", "bash --posix", "busybox sh"];
/// The shells on one server, and one shell on the others: a version of tmux does not know which shell
/// calls it.
pub const SERVERS_AND_SHELLS: [(&str, &[&str]); 5] = [
    ("tmux-3-0", &["dash"]),
    ("tmux-3-4", &["dash"]),
    ("sshd", &SHELLS),
    ("tmux-3-8", &["dash"]),
    ("tmux-next", &["dash"]),
];
/// This server sets no locale.
const WITHOUT_PAM: u16 = 2227;

/// `serve <name>` runs the jobs that come as files, in its own process. It waits at a pipe: looking for
/// a file again and again kept a processor busy. `before` sets the option as an older hook of the same
/// process did, `value` prints it.
const SETUP: &str = r#"pid=$(tmux -L "${d##*/}" display-message -p '#{pid}' 2>/dev/null) && kill $pid && sleep 0.2
rm -rf "$d"; mkdir -p "$d/home/.mremotex" "$d/bb" "$d/fake"
cat >"$d/home/.mremotex/agent-status.sh" <<'SCRIPT'
TEXT
SCRIPT
cat >"$d/serve" <<'END'
name=$1 d=${0%/*} pid=$$
stat=$(cat /proc/$$/stat); set -- ${stat##*) }; start=${20}
before() { tmux set-option -p -t "$TMUX_PANE" @mremotex_status "1:$1:$2:$pid:$start"; }
value() { tmux show-options -p -v -t "$TMUX_PANE" @mremotex_status 2>/dev/null; }
mkfifo "$d/$name.begin" "$d/$name.end"
# Open both ways: no open waits then. The end of a child would break that off in dash, but not a read.
exec 8<>"$d/$name.begin" 9<>"$d/$name.end"
echo "$TMUX_PANE $pid $start" >"$d/$name.up"
while read -r _ <&8; do
  . "$d/$name.job" >"$d/$name.said" 2>&1 8>&- 9>&-
  echo >&9
done
END
cp "$d/serve" "$d/qwen"
for name in claude codex agy node opencode opencode2 opencode.exe; do cp /bin/bash "$d/$name"; done
for name in awk cat date timeout tr; do ln -s "$(command -v busybox)" "$d/bb/$name"; done
"#;

pub struct Stand {
    pub host: &'static str,
    /// Of its own tmux.
    pub name: String,
    pub folder: String,
    session: TestSession,
}

impl Stand {
    /// With a pane for each agent.
    pub async fn new(host: &'static str) -> Self {
        let stand = Self::empty(host).await;
        for agent in AGENTS {
            let run = stand.run(agent);
            stand.open(program(agent), &run).await;
        }
        stand
    }

    pub async fn empty(host: &'static str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("hook-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let (_file, keys) = new_store();
        let mut request = request(host, WITHOUT_PAM, password());
        request.begin = Begin::Wait;
        let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
        let event = session.event().await;
        assert!(matches!(event, SessionEvent::LoggedIn), "{event:?}");
        let stand = Self {
            host,
            folder: format!("/home/mrx/{name}"),
            name,
            session,
        };
        stand.sh(&SETUP.replacen("TEXT\n", script::TEXT, 1)).await;
        // Something has to keep tmux alive.
        stand
            .tmux("-f /dev/null new-session -d -s x -x 100 -y 30 'sleep 1000'")
            .await;
        stand
    }

    /// Runs a script of the test itself, with `$d` for the folder. It must not fail.
    pub async fn sh(&self, script: &str) -> String {
        let script = format!("set -e; d={}\n{script}\n", self.folder);
        let limits = ExecLimits {
            time: PATIENCE * 4,
            bytes: 1024 * 1024,
        };
        let handle = &self.session.handle;
        let answer = handle.exec("/bin/sh", script.into_bytes(), limits);
        let output = answer.await.unwrap().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status, Some(0), "{}: {stderr}", self.host);
        String::from_utf8(output.stdout).unwrap()
    }

    pub async fn tmux(&self, arguments: &str) -> String {
        self.sh(&format!("tmux -L {} {arguments}", self.name)).await
    }

    /// What starts the program that stands for an agent.
    pub fn run(&self, agent: Agent) -> String {
        let (d, program) = (&self.folder, program(agent));
        match agent {
            // A script that node runs.
            Agent::Qwen => format!("{d}/node {d}/qwen qwen"),
            _ => format!("{d}/{program} {d}/serve {program}"),
        }
    }

    /// Starts a command in a new window and waits until the program `name` in it is ready.
    /// Returns its pane, process and start.
    pub async fn open(&self, name: &str, command: &str) -> [String; 3] {
        self.tmux(&format!("new-window -d -t x: \"exec {command}\""))
            .await;
        self.ready(name).await
    }

    /// Waits for the program `name`. Returns its pane, process and start.
    pub async fn ready(&self, name: &str) -> [String; 3] {
        let wait = format!(
            "i=0; until [ -s $d/{name}.up ]; do i=$((i+1)); [ $i -lt 400 ]; sleep 0.05; done; cat $d/{name}.up"
        );
        let up = self.sh(&wait).await;
        let mut words = up.split_whitespace().map(str::to_owned);
        std::array::from_fn(|_| words.next().unwrap())
    }

    /// Lets the program `name` run a script and returns all that it has printed.
    pub async fn job(&self, name: &str, script: &str) -> String {
        self.sh(&format!(
            "cat >$d/{name}.job <<'JOB'\n{script}\nJOB\n\
             echo >$d/{name}.begin; read -r _ <$d/{name}.end; cat $d/{name}.said"
        ))
        .await
    }

    /// What an agent runs for a word: its command, here in a shell of choice.
    pub fn hook(&self, shell: &str, agent: Agent, word: &str) -> String {
        let command = script::command(agent, word).replacen("/bin/sh", shell, 1);
        let command = command.replace('\'', r"'\''");
        let d = &self.folder;
        let path = match shell {
            "busybox sh" => format!("{d}/fake:{d}/bb:$PATH"),
            // Only the Ubuntu of `sshd` has others. See tests/fixture/Dockerfile.
            "bash --posix" => format!("{d}/fake:/opt/gnu:$PATH"),
            _ => format!("{d}/fake:$PATH"),
        };
        format!("HOME={d}/home PATH={path} setsid -w /bin/sh -c '{command}'")
    }

    /// Ends the server of tmux by the process that it names itself.
    pub async fn stop(self) {
        let pid = self.tmux("display-message -p '#{pid}'").await;
        self.sh(&format!("kill {}", pid.trim())).await;
    }
}

pub fn program(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Antigravity => "agy",
        Agent::Qwen => "qwen",
        Agent::OpenCode => "opencode",
    }
}
