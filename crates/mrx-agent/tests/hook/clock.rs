//! Events by a clock that was put back, says no nanoseconds or is not there.

use mrx_core::Agent;

use super::order::{FAKE_DATE, state};
use super::stand::{SHELLS, Stand};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_clock_does_not_stop_the_events() {
    // The time of the clock, the time of an older event and whose it was, the word of the new one
    // and what is there after it.
    let own = "$pid:$start";
    let cases = [
        // Without nanoseconds the last one of a second counts, in both orders.
        (
            "1800000000 %N",
            "1800000000000000000",
            "working:none",
            own,
            "permission",
            "blocked",
        ),
        (
            "1800000000 N",
            "1800000000000000000",
            "blocked:permission",
            own,
            "tool",
            "working",
        ),
        (
            "1800000000",
            "1800000000000000000",
            "blocked:permission",
            own,
            "tool",
            "working",
        ),
        // It has begun before the end and comes after it.
        (
            "1800000000 000000001",
            "1800000000000000002",
            "gone:none",
            own,
            "tool",
            "gone",
        ),
        (
            "1800000000 000000003",
            "1800000000000000002",
            "gone:none",
            own,
            "start",
            "idle",
        ),
        // The clock was put back, by an hour and by less than a minute.
        (
            "1800000000 000000001",
            "1800003600000000000",
            "blocked:permission",
            own,
            "tool",
            "working",
        ),
        (
            "1800000000 000000001",
            "1800000060000000001",
            "blocked:permission",
            own,
            "tool",
            "working",
        ),
        (
            "1800000000 000000001",
            "1800000060000000000",
            "blocked:permission",
            own,
            "tool",
            "blocked",
        ),
        // An agent that was there before, or the same number of another process.
        (
            "1800000000 000000001",
            "1800000030000000000",
            "blocked:permission",
            "1:$start",
            "tool",
            "working",
        ),
        (
            "1800000000 000000001",
            "1800000030000000000",
            "blocked:permission",
            "$pid:1",
            "tool",
            "working",
        ),
        // No clock at all.
        (
            "",
            "1700000000000000000",
            "blocked:permission",
            own,
            "tool",
            "blocked",
        ),
        (
            "18e8 5",
            "1700000000000000000",
            "blocked:permission",
            own,
            "tool",
            "blocked",
        ),
    ];
    let stand = Stand::new("tmux-3-0").await;
    stand.sh(FAKE_DATE).await;
    for shell in SHELLS {
        let mut job = String::new();
        for (now, then, before, whose, word, _) in cases {
            let hook = stand.hook(shell, Agent::Claude, word);
            job += &format!(
                "tmux set-option -p -t $TMUX_PANE @mremotex_status \"1:{then}:claude:{before}:{whose}\"\n\
                 export NOW='{now}'; echo '{{}}' | {hook}; value\n"
            );
        }
        let said = stand.job("claude", &job).await;
        assert_eq!(said.lines().count(), cases.len(), "{said}");
        for (option, case) in said.lines().zip(cases) {
            assert_eq!(state(option), case.5, "{shell}: {case:?}");
        }
    }
    stand.stop().await;
}
