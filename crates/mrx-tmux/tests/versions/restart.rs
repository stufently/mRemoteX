//! tmux starts anew and gives the numbers of its sessions to others.

use mrx_tmux::end::EndProblem;

use super::stand::{SERVERS, Stand};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn another_session_with_the_same_number_is_left_alone() {
    for server in &SERVERS {
        let mut stand = Stand::new(server).await;
        let version = server.version;
        let old = stand.created("mine", "").await;
        assert_eq!(old.id, 0);
        stand
            .sh("echo 'new-session -d -s other' >~/.tmux.conf")
            .await;
        stand.stop_tmux().await;

        // Nothing runs: neither command may start tmux, which would make `other`.
        stand.attach(&old).await;
        assert_ne!(stand.exited().await, None);
        assert_eq!(stand.end(&old).await, Err(EndProblem::Gone), "{version:?}");
        assert!(stand.names().await.is_empty(), "{version:?}");

        stand
            .sh("tmux start-server \\; new-session -d -s mine")
            .await;
        let other = stand.poll().await.sessions.into_iter();
        let other = other.map(|session| (session.key.id, session.name));
        let other: Vec<_> = other.collect();
        assert!(other.contains(&(0, "other".to_owned())), "{other:?}");

        stand.attach(&old).await;
        assert_eq!(stand.exited().await, Some(0), "{version:?}");
        assert_eq!(stand.end(&old).await, Err(EndProblem::Gone), "{version:?}");
        assert_eq!(stand.names().await, ["other", "mine"], "{version:?}");
    }
}
