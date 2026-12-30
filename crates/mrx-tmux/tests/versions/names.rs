//! Names and folders that would like to be commands.

use mrx_tmux::create::CreateProblem;

use super::stand::{SERVERS, Stand};

const NAMES: [&str; 14] = [
    "it's",
    "a;",
    "#(touch /tmp/pwn) #{pid}",
    "-x",
    "$0",
    "☃",
    "$(touch /tmp/pwn) `touch /tmp/pwn` ; touch /tmp/pwn",
    "##[x] #[fg=red] #,",
    "100% %H !! ~",
    "=a",
    "$ $1 $☃",
    "@0",
    "%0",
    "\"} ; kill-session",
];

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_name_and_a_folder_stay_as_typed() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        // These are bad names.
        let folders = [("home", "$HOME"), ("odd", "a.b:c\\d\ne")];
        for (name, folder) in NAMES.map(|name| (name, name)).into_iter().chain(folders) {
            // One with a slash is two folders.
            let folder = format!("~/t/dir/{folder}");
            let quoted = folder.replace('\'', r"'\''");
            stand
                .sh(&format!("d='{quoted}'; mkdir -p -- \"$HOME/${{d#??}}\""))
                .await;
            let created = stand.create(name, &folder, "pwd >~/t/pwd").await;
            let created = created.unwrap_or_else(|p| panic!("{:?} {name}: {p:?}", server.version));
            assert!(!created.incomplete, "{:?} {name}", server.version);

            let found = stand.poll().await;
            let session = found.sessions.iter().find(|s| s.key == created.key);
            assert_eq!(session.unwrap().name, name, "{:?}", server.version);
            let pwd = stand.file("~/t/pwd").await;
            assert_eq!(pwd.trim_end(), folder.replacen('~', "/home/mrx", 1));
            stand.sh("rm ~/t/pwd").await;
        }
        assert_eq!(stand.names().await.len(), NAMES.len() + folders.len());
        stand.sh("test ! -e /tmp/pwn").await;
    }
}

/// The tree shows the same numbers and names as the line at the bottom of tmux.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_pane_has_the_place_that_a_person_sees() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        stand
            .sh(
                r#"tmux new-session -d -s work; tmux set-option -g base-index 3
                tmux set-option -g pane-base-index 1; tmux new-window -d -t work -n 'a:b "☃" #x'
                tmux split-window -d -t work:3"#,
            )
            .await;
        let seen =
            "tmux -u list-panes -s -t work -F '#{window_index}:#{window_name}.#{pane_index}'";
        let seen = stand.sh(seen).await;
        assert!(seen.contains("3:a:b \"☃\" #x.2\n"), "{seen}");
        let found = stand.poll().await;
        let places = found.sessions[0].panes.iter().map(|pane| &pane.place);
        let places: String = places
            .map(|place| format!("{}:{}.{}\n", place.window, place.name, place.pane))
            .collect();
        assert_eq!(places, seen, "{:?}", server.version);
    }
}

/// tmux takes `-t '=$0'` for the number of a session.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_name_like_a_number_leaves_that_session_alone() {
    for server in &SERVERS {
        let mut stand = Stand::new(server).await;
        stand.sh("tmux new-session -d -s work").await;
        let first = stand.poll().await.sessions[0].key;
        assert_eq!(first.id, 0);
        // Somebody works there: tmux prefers the session of the last client.
        stand.attached(&first).await;
        let second = stand.created("$0", "echo typed >~/t/typed").await;
        assert_ne!(second.id, 0);
        assert_eq!(stand.file("~/t/typed").await, "typed\n");
        let screen = stand.sh("tmux capture-pane -p -t '$0:'").await;
        assert!(!screen.contains("typed"), "{:?}: {screen}", server.version);
        let option = stand.sh("tmux show-options -t '$0'").await;
        assert!(!option.contains("destroy-unattached"), "{option}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn without_the_folder_nothing_is_created() {
    for server in &SERVERS {
        let stand = Stand::new(server).await;
        stand.sh("echo x >~/t/file").await;
        for folder in [
            "~/t/missing",
            "/missing",
            "t/missing",
            "~/t/file",
            "-",
            "~root",
        ] {
            let created = stand.create("x", folder, "").await;
            let version = server.version;
            assert_eq!(
                created,
                Err(CreateProblem::NoFolder),
                "{version:?} {folder}"
            );
        }
        assert!(stand.names().await.is_empty());
    }
}
