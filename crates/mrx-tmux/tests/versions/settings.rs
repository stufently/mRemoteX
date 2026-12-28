//! What the user of the server has set, or has not.

use super::stand::{SERVERS, Stand, WITH_PAM, WITHOUT_PAM};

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
