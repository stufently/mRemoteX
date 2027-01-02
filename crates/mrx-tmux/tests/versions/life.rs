//! A session from its creation to its end.

use mrx_tmux::create::CreateProblem;
use mrx_tmux::end::EndProblem;

use super::client::shown;
use super::stand::{SERVERS, Stand, WITH_PAM};

async fn live_and_end(mut stand: Stand) {
    let version = stand.server.version;
    let nothing = stand.poll().await;
    assert_eq!(nothing.version, version);
    assert!(nothing.sessions.is_empty());
    assert_eq!(nothing.exit_unattached, None);

    // tmux would take the semicolon and the backslash at the end.
    let command = "echo \"it's #{pid}\" >~/t/typed\\;";
    let key = stand.created("billing", command).await;
    assert_eq!(stand.file("~/t/typed\\;").await, "it's #{pid}\n");

    let found = stand.poll().await;
    assert_eq!(found.exit_unattached, Some(false));
    assert_eq!(found.clients, Some(vec![]));
    let [session] = &found.sessions[..] else {
        panic!("{version:?}: {found:?}");
    };
    assert_eq!((session.key, session.name.as_str()), (key, "billing"));
    assert_eq!((session.attached, session.windows), (0, 1));
    assert!(!session.destroy_unattached);

    let again = stand.create("billing", "", "").await;
    assert_eq!(again, Err(CreateProblem::NameTaken), "{version:?}");

    let pid = stand.attached(&key).await;
    let found = stand.poll().await;
    assert_eq!(shown(&found), Some(vec![(pid, key.id)]));
    assert_eq!(found.sessions[0].attached, 1);
    stand.detach().await;
    assert_eq!(stand.poll().await.sessions[0].attached, 0);

    assert_eq!(stand.end(&key).await, Ok(()), "{version:?}");
    assert!(stand.poll().await.sessions.is_empty());
    assert_eq!(stand.end(&key).await, Err(EndProblem::Gone), "{version:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_session_is_created_seen_shown_and_ended() {
    for server in &SERVERS {
        live_and_end(Stand::new(server).await).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_login_shell_can_be_fish_or_tcsh() {
    for user in ["mrx-fish", "mrx-tcsh"] {
        let stand = Stand::with(&SERVERS[2], WITH_PAM, user).await;
        // Otherwise this would be the test above.
        let shell = stand.sh("getent passwd \"$(id -u)\"").await;
        assert!(shell.trim_end().ends_with(&user[4..]), "{shell}");
        live_and_end(stand).await;
    }
}

/// The last session takes the server with it, which must not look like a failure.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_only_session_ends_every_time() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        for _ in 0..20 {
            let key = stand.created("one", "").await;
            assert_eq!(stand.end(&key).await, Ok(()), "{:?}", server.version);
            // A session created meanwhile can be lost: that is the next test.
            let pid = key.server_pid;
            stand
                .sh(&format!(
                    "while kill -0 {pid} 2>/dev/null; do sleep 0.01; done"
                ))
                .await;
        }
    }
}

/// tmux 3.4 and 3.8a do it by themselves, once in some thousand times: the call comes while the
/// server of tmux ends with its last session. Here it stands still until the call waits for it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_session_is_lost_with_the_tmux_that_ends() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        let pid = stand.created("old", "").await.server_pid;
        stand.sh(&format!("kill -STOP {pid}")).await;
        let end = format!(
            "i=0; until [ \"$(grep -c '/tmux-.*/default' /proc/net/unix)\" -ge 2 ]\n\
             do i=$((i+1)); [ $i -lt 400 ]; sleep 0.05; done; kill -KILL {pid}"
        );
        let (created, _) = tokio::join!(stand.create("new", "", ""), stand.sh(&end));
        let version = server.version;
        assert_eq!(created, Err(CreateProblem::TmuxEnded), "{version:?}");
        assert!(stand.poll().await.sessions.is_empty(), "{version:?}");
        // Nothing is left that would be in the way.
        stand.created("new", "").await;
    }
}
