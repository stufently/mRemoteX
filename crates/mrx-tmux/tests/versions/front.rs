//! Where the keys of a person go.

use mrx_tmux::front::{self, Front};

use super::stand::{SERVERS, Stand, mark};

impl Stand {
    async fn front(&self, client: u32) -> Option<Front> {
        let mark = mark();
        let output = self.exec(front::script(&mark)).await;
        front::read(client, &mark, &output.stdout)
    }
}

/// What breaks: a path is typed into another pane than the one that it was pasted into.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_client_that_shows_something_else_is_noticed() {
    for server in &SERVERS {
        let version = server.version;
        let mut stand = Stand::new(server).await;
        let key = stand.created("shown", "").await;
        let other = stand.created("other", "").await;
        let here = format!("\\${}", key.id);
        stand.sh(&format!("tmux split-window -d -t {here}:")).await;
        let pid = stand.attached(&key).await;
        let before = stand.front(pid).await;
        assert!(before.is_some(), "{version:?}");
        assert_eq!(stand.front(pid).await, before, "{version:?}");
        assert_eq!(stand.front(pid + 1).await, None, "{version:?}");

        let together = |is_on| format!("tmux set-option -w -t {here}: synchronize-panes {is_on}");
        stand.sh(&together("on")).await;
        assert_eq!(stand.front(pid).await, None, "{version:?}: several panes");
        stand.sh(&together("off")).await;
        assert_eq!(stand.front(pid).await, before, "{version:?}");

        let steps = [
            (
                "another program",
                format!(
                    "tmux respawn-pane -k -t {here}: 'exec sleep 1000'\n\
                     until [ \"$(tmux display-message -p -t {here}: '#{{pane_current_command}}')\" = sleep ]\n\
                     do sleep 0.01; done"
                ),
            ),
            ("another pane", format!("tmux select-pane -t {here}:.+")),
            ("its history", format!("tmux copy-mode -t {here}:")),
            ("another window", format!("tmux new-window -t {here}:")),
            (
                "another session",
                format!("tmux switch-client -t \\${}:", other.id),
            ),
        ];
        let mut last = before;
        for (name, step) in steps {
            stand.sh(&step).await;
            let now = stand.front(pid).await;
            assert!(now.is_some() && now != last, "{version:?}: {name}");
            last = now;
        }
    }
}
