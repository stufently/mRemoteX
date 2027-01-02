//! A question on a real screen, and the key that answers it. The program there only shows what Claude
//! has shown, and keeps every key that it gets.

use mrx_agent::dialog::{Dialog, parse};
use mrx_core::Agent;
use mrx_tmux::ask::{self, Look, Pane, Pressed};

use super::stand::{SERVERS, Stand, mark};

const SAMPLE: &str =
    include_str!("../../../mrx-agent/tests/screen/samples/claude-2.1.358-bash-130.txt");
const BEGIN: &str = r#"
tmux new-session -d -s ask -x 130 -y 45 'exec sh ~/t/agent'
tmux set-option -g status off
i=0; until [ -e ~/t/keys ] || [ $i = 200 ]; do i=$((i+1)); sleep 0.05; done
pid=$(tmux display-message -p -t ask: '#{pane_pid}')
start=$(cut -d ' ' -f 22 /proc/$pid/stat)
tmux set-option -p -t ask: @mremotex_status "1:1798300000000000001:claude:blocked:permission:$pid:$start"
tmux display-message -p -t ask: '#{pid} #{start_time} #{pane_id}'
"#;
const AGENT: &str = r#"
stty raw -echo
printf '\033[2J\033[H'
awk '{ printf "%s%s", sep, $0; sep = "\r\n" }' ~/t/dialog
exec dd bs=1 of=$HOME/t/keys 2>/dev/null
"#;

impl Stand {
    async fn look(&self, pane: &Pane) -> Look {
        let mark = mark();
        let output = self.exec(ask::script(pane, &mark)).await;
        ask::read(pane, &mark, &output.stdout).expect("the pane")
    }

    async fn press(&self, pane: &Pane, look: &Look, dialog: &Dialog) -> Pressed {
        let mark = mark();
        let script = ask::press(pane, &look.who, &dialog.region, 1, &mark).unwrap();
        let output = self.exec(script).await;
        ask::pressed(&mark, &output.stdout)
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_key_goes_only_to_the_same_question() {
    for server in &SERVERS {
        let version = server.version;
        let stand = Stand::new(server).await;
        let dialog = SAMPLE.trim_end();
        let files = [("agent", AGENT), ("dialog", dialog)];
        for (name, text) in files {
            stand
                .sh(&format!("cat >~/t/{name} <<'the end'\n{text}\nthe end"))
                .await;
        }
        let place = stand.sh(BEGIN).await;
        let place: Vec<_> = place.trim().split(' ').collect();
        let pane = Pane {
            server_pid: place[0].parse().unwrap(),
            server_start: place[1].parse().unwrap(),
            pane: place[2][1..].parse().unwrap(),
        };
        let look = stand.look(&pane).await;
        assert!(
            look.can_compare && look.who.asks(Agent::Claude),
            "{version:?}"
        );
        let question = parse(Agent::Claude, &look.screen).expect("the dialog");
        assert_eq!(question.content, ["touch /tmp/made"]);

        // Everything that can have happened since, and what makes it good again.
        let row = dialog
            .lines()
            .position(|line| line == " touch /tmp/made")
            .unwrap()
            + 1;
        let writes = |text: &str| {
            format!(
                "printf '\\033[{row};1H{text}' >\"$(tmux display-message -p -t ask: '#{{pane_tty}}')\""
            )
        };
        let (other, same) = (writes(" touch /tmp/mad3"), writes(" touch /tmp/made"));
        let status = |stamp| {
            format!(
                "value=$(tmux show-options -p -v -t ask: @mremotex_status)\n\
                 tmux set-option -p -t ask: @mremotex_status \"1:{stamp}:${{value#*:*:}}\""
            )
        };
        let (next, last) = (status("1798300000000000002"), status("1798300000000000001"));
        for (change, back) in [
            (&*other, &*same),
            (&next, &last),
            ("tmux copy-mode -t ask:", "tmux send-keys -t ask: -X cancel"),
            (
                "tmux set-option -w -t ask: synchronize-panes on",
                "tmux set-option -w -t ask: synchronize-panes off",
            ),
            ("tmux select-pane -t ask: -d", "tmux select-pane -t ask: -e"),
        ] {
            stand.sh(change).await;
            let pressed = stand.press(&pane, &look, &question).await;
            assert_eq!(pressed, Pressed::Changed, "{version:?}: {change}");
            stand.sh(back).await;
        }
        let sent = stand.press(&pane, &look, &question).await;
        assert_eq!(sent, Pressed::Sent, "{version:?}");
        // The last key is of the test itself: nothing but the one answer has come before it.
        let keys = "tmux send-keys -t ask: -l Z
             i=0; until grep -q Z ~/t/keys || [ $i = 200 ]; do i=$((i+1)); sleep 0.05; done
             cat ~/t/keys";
        assert_eq!(stand.sh(keys).await, "1Z", "{version:?}");
        let again = "rm ~/t/keys; tmux respawn-pane -k -t ask: 'exec sh ~/t/agent'
             i=0; until [ -e ~/t/keys ] || [ $i = 200 ]; do i=$((i+1)); sleep 0.05; done";
        for (change, expected) in [(&*writes("\\033[2J"), "1ZZ"), (again, "Z")] {
            stand.sh(change).await;
            let pressed = stand.press(&pane, &look, &question).await;
            assert_eq!(pressed, Pressed::Changed, "{version:?}: {change}");
            assert_eq!(stand.sh(keys).await, expected, "{version:?}: {change}");
        }
        // The agent has ended. Its pane, its last report and its dialog are still there.
        let helper = "sleep 1000 </dev/null >/dev/null 2>&1 &
             pid=$!; start=$(cut -d ' ' -f 22 /proc/$pid/stat)
             tmux set-option -p -t ask: @mremotex_status \
                 \"1:1798300000000000003:claude:blocked:permission:$pid:$start\"
             echo $pid";
        let helper = stand.sh(helper).await;
        let look = stand.look(&pane).await;
        assert!(look.who.asks(Agent::Claude), "{version:?}");
        let end = format!("kill {}; sleep 0.2", helper.trim());
        stand.sh(&end).await;
        let pressed = stand.press(&pane, &look, &question).await;
        assert_eq!(
            pressed,
            Pressed::Changed,
            "{version:?}: the agent has ended"
        );
        assert_eq!(stand.sh(keys).await, "ZZ", "{version:?}");
        stand.stop_tmux().await;
    }
}
