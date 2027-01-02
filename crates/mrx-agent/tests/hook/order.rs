//! Which of several events stays, and what is not written at all.

use mrx_core::Agent;

use super::stand::{SERVERS, Stand};

/// `date` that says what the test wants. An agent gives its environment to its hooks.
pub const FAKE_DATE: &str =
    "printf '#!/bin/sh\\necho \"$NOW\"\\n' >$d/fake/date; chmod +x $d/fake/date";

pub fn state(option: &str) -> &str {
    option
        .splitn(4, ':')
        .nth(3)
        .unwrap()
        .split(':')
        .next()
        .unwrap()
}

/// In a client that is attached a change draws the whole screen anew.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn what_changes_nothing_is_not_written() {
    for host in SERVERS {
        let stand = Stand::new(host).await;
        let hook = |word| stand.hook("dash", Agent::Claude, word);
        let (tool, stop) = (hook("tool"), hook("stop"));
        stand.tmux("set-option -g status off").await;
        stand
            .sh(&format!(
                "(sleep 100 | TERM=xterm script -qfc 'tmux -L {} attach -t x' $d/screen) >/dev/null 2>&1 &\n\
                 i=0; until [ -s $d/screen ]; do i=$((i+1)); [ $i -lt 100 ]; sleep 0.05; done",
                stand.name
            ))
            .await;
        // The bytes that the client has got: until there are no more for a while, and after that.
        let size = "size() { a=-1; b=$(stat -c %s $d/screen); while [ $a != $b ]; do a=$b; sleep 0.3; b=$(stat -c %s $d/screen); done; echo $b; }";
        // The first screen can come late, but what is written again comes each time.
        let said = stand
            .job(
                "claude",
                &format!(
                    "{size}\necho '{{}}' | {tool}\n\
                     for try in 1 2 3 4 5; do a=$(size)\n\
                     for i in 1 2 3; do echo '{{}}' | {tool}; done; b=$(size); [ $a != $b ] || break; done\n\
                     echo $a; echo $b\n\
                     echo '{{}}' | {stop}; size; value; echo '{{}}' | {stop}; value"
                ),
            )
            .await;
        let lines: Vec<_> = said.lines().collect();
        assert_eq!(lines[0], lines[1], "{host}: written again");
        assert_ne!(lines[1], lines[2], "{host}: the test sees no change at all");
        // Every end is a new one.
        assert_eq!((state(lines[3]), state(lines[4])), ("done", "done"));
        assert_ne!(lines[3], lines[4], "{host}");
        stand.stop().await;
    }
}

/// Agents run hooks at the same time, and they end in any order.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_newest_of_many_events_stays() {
    // Each with 30 hooks at once.
    const ROUNDS: usize = 5;
    let hosts = SERVERS.map(|host| {
        tokio::spawn(async move {
            let stand = Stand::new(host).await;
            stand.sh(FAKE_DATE).await;
            let words = ["prompt", "permission", "stop"];
            let hooks = words.map(|word| stand.hook("dash", Agent::Claude, word));
            // The newest one is another one in each round. It begins with what an agent has left
            // that was there before, by a clock that was ahead.
            let job = format!(
                "echo '{{}}' >$d/input\n\
                 for round in $(seq {ROUNDS}); do\n\
                 tmux set-option -p -t $TMUX_PANE @mremotex_status 1:1900000000000000000:claude:done:none:1:1\n\
                 for i in $(seq 30); do\n\
                 n=$(((i * 7 + round) % 30)); export NOW=\"1800000000 0000000$((n + 10))\"\n\
                 case $((n % 3)) in\n0) {} <$d/input & ;;\n1) {} <$d/input & ;;\n2) {} <$d/input & ;;\nesac\n\
                 done; wait; value; done",
                hooks[0], hooks[1], hooks[2]
            );
            let said = stand.job("claude", &job).await;
            assert_eq!(said.lines().count(), ROUNDS, "{said}");
            for option in said.lines() {
                assert!(option.starts_with("1:1800000000000000039:claude:done:"), "{host}: {option}");
            }
            stand.stop().await;
        })
    });
    for host in hosts {
        host.await.unwrap();
    }
}

/// Any program can set the option.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn what_somebody_else_has_written_goes() {
    for host in SERVERS {
        let stand = Stand::new(host).await;
        let hook = stand.hook("dash", Agent::Claude, "tool");
        let mut job = String::new();
        let values = [
            "zzz",
            "2:x",
            "$(touch $d/pwn)",
            "a[$(touch $d/pwn)]",
            "#(touch $d/pwn)",
            "1:}},#{pid}",
            "",
        ];
        for value in values {
            job += &format!(
                "tmux set-option -p -t $TMUX_PANE @mremotex_status '{value}'\necho '{{}}' | {hook}; value\n"
            );
        }
        let said = stand.job("claude", &job).await;
        assert_eq!(said.lines().count(), values.len(), "{said}");
        assert!(
            said.lines().all(|option| state(option) == "working"),
            "{host}: {said}"
        );
        stand.sh("[ ! -e $d/pwn ]").await;
        stand.stop().await;
    }
}
