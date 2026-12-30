//! What the user of the server has set, or has not.

use super::client::attach;
use super::stand::{SERVERS, Stand, WITH_PAM, WITHOUT_PAM, log_in};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_new_session_outlives_its_clients() {
    for server in &SERVERS {
        let mut stand = Stand::new(server).await;
        let version = server.version;
        stand
            .sh("echo 'set-option -g destroy-unattached on' >~/.tmux.conf")
            .await;
        let key = stand.created("stays", "").await;
        assert!(!stand.poll().await.sessions[0].destroy_unattached);
        stand.attached(&key).await;
        // The setting works: a session without our care ends.
        stand.sh("tmux new-session -d -s goes").await;
        assert_eq!(stand.names().await, ["stays"], "{version:?}");

        stand
            .sh("tmux set-option -u -t '$0' destroy-unattached")
            .await;
        assert!(stand.poll().await.sessions[0].destroy_unattached);
        stand
            .sh("tmux set-option -t '$0' destroy-unattached off")
            .await;
        stand.detach().await;
        assert_eq!(stand.names().await, ["stays"], "{version:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_server_without_sessions_is_no_problem() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        stand
            .sh("tmux start-server \\; set-option -s exit-empty off \\; set-option -s exit-unattached off")
            .await;
        let found = stand.poll().await;
        assert!(found.sessions.is_empty());
        assert_eq!(found.exit_unattached, Some(false), "{:?}", server.version);
        stand.sh("tmux set-option -s exit-empty on").await;
    }
}

/// With exit-unattached the end of the only session with a client takes the others along.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_end_of_one_session_can_end_all() {
    for server in &SERVERS {
        for is_other_shown in [false, true] {
            let mut stand = Stand::new(server).await;
            let version = &server.version;
            let key = stand.created("shown", "").await;
            let other = stand.created("other", "").await;
            // Both clients are in their sessions before the setting comes.
            let mut second = log_in(stand.host(), WITHOUT_PAM, "mrx").await;
            if is_other_shown {
                attach(&mut second, &other, None, version).await;
            }
            stand.attached(&key).await;
            let clients = 1 + usize::from(is_other_shown);
            while stand.poll().await.clients.unwrap().len() < clients {}
            stand.sh("tmux set-option -s exit-unattached on").await;
            assert_eq!(stand.poll().await.exit_unattached, Some(true));

            assert_eq!(stand.end(&key).await, Ok(()), "{version:?}");
            stand.exited().await;
            if is_other_shown {
                assert_eq!(stand.names().await, ["other"], "{version:?}");
                stand.sh("tmux set-option -s exit-unattached off").await;
            } else {
                let pid = key.server_pid;
                stand
                    .sh(&format!(
                        "i=0; while kill -0 {pid} 2>/dev/null\n\
                         do i=$((i+1)); [ $i -lt 200 ]; sleep 0.05; done"
                    ))
                    .await;
                assert!(stand.names().await.is_empty(), "{version:?}");
            }
        }
    }
}

/// A command over SSH has no locale without PAM. An agent would write question marks then.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_new_session_is_utf_8() {
    for server in &SERVERS {
        for port in [WITH_PAM, WITHOUT_PAM] {
            let stand = Stand::with(server, port, "mrx").await;
            stand.created("x", "locale charmap >~/t/charmap").await;
            let charmap = stand.file("~/t/charmap").await;
            assert_eq!(charmap, "UTF-8\n", "{:?} {port}", server.version);
        }
    }
}
