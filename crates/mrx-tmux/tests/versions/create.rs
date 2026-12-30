//! A new session, from its creation to the client in it: what a tab does over one connection.

use mrx_tmux::create::CreateProblem;

use super::client::shown;
use super::stand::{SERVERS, Stand};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_new_session_is_shown_over_the_same_connection() {
    for server in &SERVERS {
        let version = server.version;
        let mut stand = Stand::new(server).await;
        // Another one, so that a mistake would find it.
        stand.created("other", "").await;
        let missing = stand.create("it's #{pid}", "~/t/a b;#{pid}", "").await;
        assert_eq!(missing, Err(CreateProblem::NoFolder), "{version:?}");
        stand.sh("mkdir ~/t/'a b;#{pid}'").await;
        let command = "pwd >~/t/folder";
        let created = stand.create("it's #{pid}", "~/t/a b;#{pid}", command).await;
        let created = created.unwrap();
        assert!(!created.incomplete, "{version:?}");
        let folder = stand.file("~/t/folder").await;
        assert!(folder.ends_with("/t/a b;#{pid}\n"), "{version:?}: {folder}");

        // The answer alone says which one it is.
        let pid = stand.attached(&created.key).await;
        let found = stand.poll().await;
        assert_eq!(shown(&found), Some(vec![(pid, created.key.id)]));
        let session = found.sessions.iter().find(|s| s.key == created.key);
        assert_eq!(session.unwrap().name, "it's #{pid}", "{version:?}");
        stand.detach().await;
        stand.stop_tmux().await;
    }
}

/// tmux says that it has created the session, and ends with it before anybody can connect.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn with_exit_unattached_a_new_session_is_gone_at_once() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        stand
            .sh("echo 'set-option -s exit-unattached on' >~/.tmux.conf")
            .await;
        let key = stand.created("billing", "").await;
        let found = stand.poll().await;
        assert!(found.sessions.is_empty(), "{:?} {key:?}", server.version);
        assert_eq!(found.exit_unattached, None, "nobody can know why");
        stand.sh("rm ~/.tmux.conf").await;
    }
}
