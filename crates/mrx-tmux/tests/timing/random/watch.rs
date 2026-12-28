use std::collections::BTreeMap;

use mrx_tmux::poll::{Found, PollProblem};
use mrx_tmux::watch::{Begins, Next, PollFailure, Watch};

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
    let mut tried_again = 0;
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut now = Clock::new().at(0);
        let mut watch = Watch::default();
        // Connections that live, when they gave no channel, and the poll on its way.
        let (mut live, mut refused, mut asked) = (vec![], BTreeMap::new(), None);
        let (mut last, mut own, mut opened, mut opening) = (0, 0, 0, false);
        let mut needs_person = false;
        for _ in 0..STEPS {
            match random.below(8) {
                0 => {
                    last += 1;
                    live.push(last);
                    match random.below(3) {
                        0 if opening => {
                            opening = false;
                            watch.own_connected(last);
                        }
                        1 => {
                            opened += 1;
                            needs_person = false;
                            watch.connected(last, Begins::ByPerson);
                        }
                        _ => {
                            opened += 1;
                            watch.connected(last, Begins::Alone);
                        }
                    }
                }
                1 => {
                    let id = random.below(last + 2);
                    live.retain(|c| *c != id);
                    refused.remove(&id);
                    asked = asked.filter(|c| *c != id);
                    watch.gone(id);
                }
                2 if opening => {
                    opening = false;
                    needs_person = random.below(2) == 0;
                    match needs_person {
                        true => watch.own_failed(),
                        false => watch.own_dropped(),
                    }
                }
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
                            refused.insert(id, now);
                        } else {
                            refused.remove(&id);
                        }
                        watch.answered(id, answer, now);
                    }
                }
                _ => now += seconds(random.below(5)),
            }
            let usable = live.iter().any(|c| !refused.contains_key(c));
            match watch.next(now) {
                Next::Poll(id) => {
                    assert_eq!(asked, None, "{seed}");
                    assert!(live.contains(&id), "{seed}");
                    if usable {
                        assert!(!refused.contains_key(&id), "{seed}");
                    } else {
                        let last = *refused.values().max().unwrap();
                        assert!(!opening && now >= last + seconds(30), "{seed}");
                        tried_again += 1;
                    }
                    if random.below(2) == 0 {
                        asked = Some(id);
                        watch.begun(id, now);
                    }
                }
                Next::At(moment) => {
                    assert!((usable || !opening) && asked.is_none(), "{seed}");
                    assert!(moment > now && moment <= now + seconds(30), "{seed}");
                }
                Next::OpenOwn => {
                    own += 1;
                    assert!(!usable && !opening && !live.is_empty(), "{seed}");
                    assert!(!needs_person, "{seed}");
                    opening = true;
                    assert!(own <= opened, "{seed}");
                }
                Next::Idle => {
                    let nobody = live.is_empty() || !usable && opening;
                    assert!(nobody || asked.is_some(), "{seed}");
                }
            }
        }
    }
    assert!(tried_again > 0);
}
