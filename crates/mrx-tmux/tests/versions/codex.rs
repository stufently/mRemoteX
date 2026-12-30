//! How the default command starts a newer Codex, an older one and none, with programs that only
//! have its name.

use super::stand::{SERVERS, Stand};

/// Both write down how they were started. The end of neither may start one again.
const NEW: &str = "#!/bin/sh\ncase $* in *-V) echo codex-cli 0.156.1; exit;; esac\n\
                   echo \"run $*\" >>~/t/runs\nexit 3";
const OLD: &str = "#!/bin/sh\ncase $* in *--no-daemon*) echo \"error: unexpected argument '--no-daemon' found\" >&2; exit 2;; esac\n\
                   echo \"run $*\" >>~/t/runs\nexit 3";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn codex_gets_the_option_that_it_knows() {
    // This one has the most shells.
    let server = SERVERS.iter().find(|server| server.version.minor == 6);
    let stand = Stand::new(server.unwrap()).await;
    for shell in ["bash --norc", "dash", "fish --no-config", "tcsh -f"] {
        for (codex, command, runs, says) in [
            (Some(NEW), "codex", "run --no-daemon\n", None),
            (Some(OLD), "codex", "run \n", None),
            (None, "codex", "", Some("not found")),
            // What a person has set, whatever comes of it.
            (Some(NEW), "codex --yolo", "run --yolo\n", None),
            (
                Some(OLD),
                "codex --no-daemon",
                "",
                Some("unexpected argument"),
            ),
        ] {
            stand
                .sh(&format!(
                    "rm -rf ~/t/bin ~/t/runs ~/t/ended; mkdir ~/t/bin; touch ~/t/runs\n\
                     echo \"set -g default-command 'env PATH=$HOME/t/bin:/usr/bin:/bin {shell}'\" >~/.tmux.conf"
                ))
                .await;
            if let Some(codex) = codex {
                stand
                    .sh(&format!(
                        "cat >~/t/bin/codex <<'END'\n{codex}\nEND\nchmod +x ~/t/bin/codex"
                    ))
                    .await;
            }
            let key = stand.created("x", command).await;
            // The shell reads this only after the command has ended.
            stand
                .sh(&format!(
                    "tmux send-keys -t '${}:' 'echo > ~/t/ended' Enter",
                    key.id
                ))
                .await;
            stand
                .sh("i=0; until [ -e ~/t/ended ]; do i=$((i+1)); [ $i -lt 400 ]; sleep 0.05; done")
                .await;
            let what = format!("{shell}: {command} of {codex:?}");
            assert_eq!(stand.sh("cat ~/t/runs").await, runs, "{what}");
            let screen = stand
                .sh(&format!("tmux capture-pane -p -J -t '${}:'", key.id))
                .await;
            match says {
                Some(says) => assert!(screen.contains(says), "{what}: {screen}"),
                // The question whether it knows the option is not seen.
                None => assert!(
                    !screen.contains("error") && !screen.contains("cli"),
                    "{what}: {screen}"
                ),
            }
            stand.stop_tmux().await;
        }
    }
    stand.sh("rm ~/.tmux.conf").await;
}
