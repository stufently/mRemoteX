use mrx_tmux::poll::{Found, PollProblem};
use mrx_tmux::watch::{Next, PollFailure, Watch};

use super::super::{Clock, found, seconds};
use super::{Random, SEEDS, STEPS};

fn answer(random: &mut Random) -> Result<Found, PollFailure> {
    match random.below(6) {
        0 | 1 => Err(PollFailure::Failed),
        2 => Err(PollFailure::NoChannel),
        3 => Err(PollFailure::Problem(PollProblem::NoTmux)),
        _ => Ok(found(&[1])),
    }
}

#[test]
fn a_server_is_polled_once_at_a_time_and_never_forgotten() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut now = Clock::new().at(0);
        let mut watch = Watch::default();
        // Connections that live, those that gave no channel, and the poll on its way.
        let (mut live, mut refused, mut asked) = (vec![], vec![], None);
        let (mut last, mut own, mut opened) = (0, 0, 0);
        for _ in 0..STEPS {
            match random.below(8) {
                0 => {
                    last += 1;
                    opened += 1;
                    live.push(last);
                    watch.connected(last);
                }
                1 => {
                    let id = random.below(last + 2);
                    live.retain(|c| *c != id);
                    asked = asked.filter(|c| *c != id);
                    watch.gone(id);
                }
                2 => watch.own_failed(),
                // An answer nobody waits for.
                3 => {
                    let id = random.below(last + 2);
                    if asked != Some(id) {
                        watch.answered(id, answer(&mut random), now);
                    }
                }
                4 | 5 => {
                    if let Some(id) = asked.take() {
                        let answer = answer(&mut random);
                        if answer == Err(PollFailure::NoChannel) {
                            refused.push(id);
                        }
                        watch.answered(id, answer, now);
                    }
                }
                _ => now += seconds(random.below(5)),
            }
            let usable = live.iter().any(|c| !refused.contains(c));
            match watch.next(now) {
                Next::Poll(id) => {
                    assert_eq!(asked, None, "{seed}");
                    assert!(live.contains(&id) && !refused.contains(&id), "{seed}");
                    if random.below(2) == 0 {
                        asked = Some(id);
                        watch.begun(id, now);
                    }
                }
                Next::At(moment) => {
                    assert!(usable && asked.is_none(), "{seed}");
                    assert!(moment > now && moment <= now + seconds(30), "{seed}");
                }
                Next::OpenOwn => {
                    own += 1;
                    assert!(!usable && !live.is_empty(), "{seed}");
                    assert!(own <= opened, "{seed}");
                }
                Next::Idle => assert!(!usable || asked.is_some(), "{seed}"),
            }
        }
    }
}
