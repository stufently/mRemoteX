//! The way to one pane, with a client that looks on.

use mrx_ssh::SessionEvent;
use mrx_tmux::SessionKey;
use mrx_tmux::pane::{self, PaneProblem, PaneTarget};
use mrx_tmux::poll::ClientFound;

use super::client::attach;
use super::stand::{SERVERS, Stand, WITH_PAM, WITHOUT_PAM, log_in, mark};

impl Stand {
    async fn open(&self, key: &SessionKey, target: PaneTarget) -> Result<(), PaneProblem> {
        let mark = mark();
        let output = self.exec(pane::script(key, target, &mark)).await;
        pane::read(&mark, &output.stdout, &output.stderr)
    }

    async fn panes(&self, key: &SessionKey) -> Vec<PaneTarget> {
        let sessions = self.poll().await.sessions;
        let session = sessions.iter().find(|session| session.key == *key);
        let panes = session.expect("the session").panes.iter();
        let target = panes.map(|pane| PaneTarget {
            window: pane.window,
            pane: pane.pane,
        });
        target.collect()
    }

    async fn clients(&self) -> Vec<ClientFound> {
        self.poll().await.clients.expect("the clients")
    }

    async fn is_zoomed(&self, target: PaneTarget) -> bool {
        let flag = "#{window_zoomed_flag}";
        let show = format!("tmux display-message -p -t @{} '{flag}'", target.window);
        self.sh(&show).await == "1\n"
    }
}

fn client(pid: u32, key: &SessionKey, target: PaneTarget) -> ClientFound {
    ClientFound {
        pid,
        session: key.id,
        window: target.window,
        pane: target.pane,
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_very_pane_comes_to_the_front() {
    for server in &SERVERS {
        let version = server.version;
        let mut stand = Stand::new(server).await;
        let key = stand.created("shown", "").await;
        let other = stand.created("other", "").await;
        stand
            .sh(&format!(
                "tmux new-window -d -t '$0:'; tmux split-window -d -t '$0:1'\n\
                 tmux new-session -d -t '$0' -s group; tmux new-window -d -t '${}:'",
                other.id
            ))
            .await;
        let panes = stand.panes(&key).await;
        let [first, second, third] = panes[..] else {
            panic!("{version:?}: {panes:?}");
        };
        let pid = stand.attached(&key).await;
        assert_eq!(stand.clients().await, [client(pid, &key, first)]);
        for target in [third, second, first, third] {
            assert_eq!(stand.open(&key, target).await, Ok(()), "{version:?}");
            let clients = stand.clients().await;
            assert_eq!(clients, [client(pid, &key, target)], "{version:?}");
        }
        // The other session of the group has the same panes and stays where it was.
        let window = stand.sh("tmux display-message -p -t group: '#{window_id}'");
        assert_eq!(window.await, format!("@{}\n", first.window), "{version:?}");

        let zoom = format!("tmux resize-pane -Z -t %{}", third.pane);
        stand.sh(&zoom).await;
        for (target, zoomed) in [(first, true), (third, true), (third, true), (second, false)] {
            assert_eq!(stand.open(&key, target).await, Ok(()), "{version:?}");
            assert_eq!(stand.is_zoomed(third).await, zoomed, "{version:?}");
        }

        // A pane of another session, one in another window, and one that has ended.
        let foreign = stand.panes(&other).await[1];
        let moved = PaneTarget {
            window: first.window,
            ..third
        };
        let kill = format!("tmux kill-pane -t %{}", first.pane);
        for (target, before) in [(foreign, ""), (moved, ""), (first, &kill)] {
            stand.sh(before).await;
            let opened = stand.open(&key, target).await;
            assert_eq!(opened, Err(PaneProblem::PaneGone), "{version:?}");
            let clients = stand.clients().await;
            assert_eq!(clients, [client(pid, &key, second)], "{version:?}");
        }
        let window = format!(
            "tmux display-message -p -t '${}:' '#{{window_id}}'",
            other.id
        );
        assert_ne!(stand.sh(&window).await, format!("@{}\n", foreign.window));

        let former = SessionKey {
            created: key.created - 1,
            ..key
        };
        let gone = Err(PaneProblem::SessionGone);
        assert_eq!(stand.open(&former, third).await, gone, "{version:?}");
        assert_eq!(stand.clients().await, [client(pid, &key, second)]);
        stand.stop_tmux().await;
        assert_eq!(stand.open(&key, third).await, gone, "{version:?}");
        assert!(stand.names().await.is_empty(), "{version:?}");
    }
}

/// Also through a login shell that is not like `sh`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_client_begins_at_the_pane() {
    let mut stands: Vec<_> = SERVERS.iter().map(|server| (server, "mrx")).collect();
    stands.extend(["mrx-fish", "mrx-tcsh"].map(|user| (&SERVERS[2], user)));
    for (server, user) in stands {
        let port = if user == "mrx" { WITHOUT_PAM } else { WITH_PAM };
        let stand = Stand::with(server, port, user).await;
        let key = stand.created("shown", "").await;
        stand
            .sh("tmux new-window -d -t '$0:'; tmux split-window -d -t '$0:1'")
            .await;
        let panes = stand.panes(&key).await;
        let target = panes[2];
        // It was in the other window.
        let missing = PaneTarget {
            window: panes[0].window,
            pane: 99,
        };
        // Without the pane the session is shown as it was.
        for pane in [target, missing] {
            let mut session = log_in(stand.host(), port, user).await;
            let pid = attach(&mut session, &key, Some(pane), &server.version).await;
            stand.arrives(pid, &key).await;
            let clients = stand.clients().await;
            assert_eq!(clients, [client(pid, &key, target)], "{user}: {pane:?}");
            session.handle.send(b"\x02d".to_vec());
            let event = session.event().await;
            assert!(matches!(event, SessionEvent::Exited { .. }), "{event:?}");
        }
        stand.stop_tmux().await;
    }
}
