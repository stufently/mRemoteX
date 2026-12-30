//! What the hooks of agents report, with programs that only have their names.

use std::time::Instant;

use mrx_agent::{Reason, Source, Status};
use mrx_core::Agent;
use mrx_tmux::Mark;
use mrx_tmux::poll::{PaneFound, Session};

use super::common::PATIENCE;
use super::stand::{SERVERS, Stand, mark};

pub const ASKS: Status = Status::NeedsInput(Some(Reason::Permission));
/// How a shell waits under another name. The name of its file is what the system shows.
pub const WAIT: &str = "-c 'read -r line; :'";

/// `~/t/agent <number>` reports as a hook does and goes on as "claude". The number is that of
/// a file with a name that is hard to read in `/proc`.
pub const AGENT: &str = r#"cat >~/t/names <<'END'
names=(plain 'a b' ') (' 'x) S 1 2' $'a\nb' '(((' ')')
END
cat >~/t/agent <<'END'
#!/bin/bash
. ~/t/names
stat=$(cat /proc/$$/stat)
set -- "$1" ${stat##*) }
tmux set-option -p -t "$TMUX_PANE" @mremotex_status \
    "1:$(date +%s%N):claude:blocked:permission:$$:${21}"
exec -a claude ~/t/"${names[$1]}" -c 'read -r line; :'
END
chmod +x ~/t/agent
bash -c '. ~/t/names; for name in "${names[@]}"; do cp /bin/bash ~/t/"$name"; done'"#;
const NAMES: usize = 7;

impl Stand {
    /// The only session, as soon as its panes are like this.
    pub async fn when(&self, is_right: impl Fn(&[PaneFound]) -> bool) -> Session {
        let start = Instant::now();
        loop {
            let session = self.poll().await.sessions.remove(0);
            if is_right(&session.panes) {
                return session;
            }
            let version = self.server.version;
            assert!(
                start.elapsed() < PATIENCE,
                "{version:?}: {:?}",
                session.panes
            );
        }
    }
}

fn reports(panes: &[PaneFound]) -> usize {
    panes.iter().filter(|pane| pane.raw.is_some()).count()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_report_lives_as_long_as_its_process() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        let version = server.version;
        stand.sh(AGENT).await;
        // The first one in a shell, which stays.
        stand.created("agents", "~/t/agent 0").await;
        for number in 1..NAMES {
            let window = format!("tmux new-window -d -t '$0:' \"$HOME/t/agent {number}\"");
            stand.sh(&window).await;
        }
        let session = stand.when(|panes| reports(panes) == NAMES).await;
        for pane in &session.panes {
            let raw = pane.raw.as_ref().unwrap();
            assert_eq!((raw.source, raw.status), (Source::Hook, ASKS));
            assert_eq!(pane.agent, Some(Agent::Claude), "{version:?}");
        }
        for shell in ["dash", "busybox sh", "bash --posix"] {
            let found = stand.poll_by(shell, mark()).await;
            assert!(found.sessions[0] == session, "{version:?} {shell}");
        }
        let now: u64 = stand.sh("date +%s").await.trim().parse().unwrap();
        let polled = stand.poll().await.server_now;
        assert!((now..now + 60).contains(&polled), "{polled}, not {now}");

        // An option of the window, which is that of another pane.
        let [killed, replaced, shared] = [0, 1, 2].map(|index| session.panes[index].pane);
        stand
            .sh(&format!(
                "value=$(tmux show-options -p -v -t %{shared} @mremotex_status)\n\
                 tmux set-option -w -t %{shared} @mremotex_status \"$value\"\n\
                 tmux split-window -d -t %{shared} 'exec bash --norc'\n\
                 pid=$(tmux show-options -p -v -t %{killed} @mremotex_status | cut -d : -f 6)\n\
                 kill -KILL \"$pid\"\n\
                 tmux respawn-pane -k -t %{replaced} 'exec bash --norc'"
            ))
            .await;
        let left = |panes: &[PaneFound]| panes.len() == NAMES + 1 && reports(panes) == NAMES - 2;
        let session = stand.when(left).await;
        for pane in session.panes {
            let is_left = pane.raw.is_some();
            assert_eq!(pane.agent.is_some(), is_left, "{version:?}");
            assert!(![killed, replaced].contains(&pane.pane) || !is_left);
        }
        // tmux itself still has both.
        for pane in [killed, replaced] {
            let show = format!("tmux show-options -p -v -t %{pane} @mremotex_status");
            assert!(stand.sh(&show).await.starts_with("1:"), "{version:?}");
        }
        stand.stop_tmux().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn an_option_of_somebody_else_is_no_report() {
    const BYTES: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
    const MARK: &str = "MRX0102030405060708";
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        stand
            .created("x", &format!("exec -a claude bash {WAIT}"))
            .await;
        stand
            .when(|panes| panes[0].agent == Some(Agent::Claude))
            .await;
        for value in [
            "$(printf '%016000d' 0)",
            "2:1798300123000000000:claude:blocked:permission:$pid:$start",
            "1:1798300123000000000:claude:blocked:permission:$pid:$start:x",
            r"1:\$(touch /tmp/pwn):`touch /tmp/pwn`:../../x:*:$pid:$start",
            "1:1798300123000000000:claude:blocked:permission:../$pid:$start",
            &format!("1:{MARK}END:claude:blocked:permission:$pid:$start"),
            &format!("x\n{MARK}END\n%0::1:{MARK}P1:claude:idle:none:$pid:$start"),
        ] {
            let value = value.replace('`', r"\`");
            stand
                .sh(&format!(
                    "pid=$(tmux display-message -p -t %0 '#{{pane_pid}}')\n\
                     start=$(sed 's/.*) //' /proc/$pid/stat | cut -d ' ' -f 20)\n\
                     tmux set-option -p -t %0 @mremotex_status \"{value}\""
                ))
                .await;
            let found = stand.poll_by("/bin/sh", Mark::new(BYTES)).await;
            let pane = &found.sessions[0].panes[0];
            let seen = (pane.agent, pane.raw.as_ref());
            assert_eq!(seen, (Some(Agent::Claude), None), "{value}");
        }
        stand.sh("test ! -e /tmp/pwn").await;
        stand.stop_tmux().await;
    }
}
