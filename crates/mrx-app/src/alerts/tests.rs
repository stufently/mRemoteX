mod agents;

use super::*;
use agents::{Agents, SECOND, tabs};

#[test]
fn a_question_has_to_last() {
    let mut agents = Agents::new();
    agents.asks(1, 0);
    for (second, expected) in [
        (0., vec![]),
        (5., vec![]),
        (5.9, vec![]),
        (6., vec![vec![1]]),
    ] {
        assert_eq!(agents.shown(second), expected, "{second}");
    }
    assert!(agents.shown(60.).is_empty(), "one is enough");
    agents.is_over(1);
    assert_eq!(agents.gone(61.), [1]);
    assert!(agents.gone(62.).is_empty());
    agents.asks(1, 62);
    assert!(agents.shown(67.).is_empty());
    assert_eq!(agents.shown(68.), [[1]], "another question");
}

#[test]
fn nobody_is_called_without_need() {
    type Change = fn(&mut Agents);
    let cases: [(&str, Change); 4] = [
        ("the window is in use", |agents| {
            agents.is_window_active = true;
        }),
        ("the setting is off", |agents| agents.is_on = false),
        ("somebody types there", |agents| {
            agents.waiting[0].is_answered = true;
        }),
        ("it waited before", |agents| {
            agents.waiting[0].question.is_new = false;
        }),
    ];
    for (why, change) in cases {
        let mut agents = Agents::new();
        agents.asks(1, 0);
        change(&mut agents);
        assert!(agents.shown(60.).is_empty(), "{why}");
    }
}

/// tmux 3.9 goes on to say that the agent waits.
#[test]
fn an_answer_takes_the_alert_away() {
    let mut agents = Agents::new();
    agents.asks(1, 0);
    agents.shown(6.);
    agents.waiting[0].is_answered = true;
    assert_eq!(agents.gone(7.), [1]);
    assert!(agents.shown(8.).is_empty());
}

#[test]
fn whoever_leaves_the_window_is_called() {
    let mut agents = Agents::new();
    agents.asks(1, 0);
    agents.is_window_active = true;
    assert!(agents.shown(8.).is_empty());
    agents.is_window_active = false;
    assert_eq!(agents.shown(9.), [[1]]);
    // To look at it is no answer, and no reason for another alert.
    agents.is_window_active = true;
    assert!(agents.shown(10.).is_empty());
    agents.is_window_active = false;
    assert!(agents.shown(20.).is_empty());
}

#[test]
fn many_at_once_are_one_alert() {
    for (count, expected) in [
        (3, vec![vec![1], vec![2], vec![3]]),
        (4, vec![vec![1, 2, 3, 4]]),
    ] {
        let mut agents = Agents::new();
        for tab in 1..=count {
            agents.asks(tab, 0);
        }
        assert_eq!(agents.shown(6.), expected);
        assert!(agents.shown(7.).is_empty());
        // One after the other is not at once.
        agents.asks(9, 1);
        assert_eq!(agents.shown(7.), [[9]]);
    }
}

#[test]
fn an_alert_for_several_stays_until_the_last_answer() {
    let mut agents = Agents::new();
    for tab in 1..=4 {
        agents.asks(tab, 0);
    }
    agents.shown(6.);
    for tab in 1..=3 {
        agents.is_over(tab);
        assert!(agents.gone(7.).is_empty());
    }
    agents.is_over(4);
    assert_eq!(agents.gone(8.), [1]);
}

#[test]
fn a_lost_server_answers_no_question() {
    let mut agents = Agents::new();
    agents.asks(1, 0);
    assert_eq!(agents.shown(6.).len(), 1);
    let asked = agents.waiting.clone();
    (agents.waiting, agents.unheard) = (Vec::new(), vec![Place::Tab(1)]);
    assert!(agents.gone(7.).is_empty());
    // The same question.
    (agents.waiting, agents.unheard) = (asked, Vec::new());
    assert!(agents.shown(60.).is_empty());
    // Another one, although the agent has waited all the time.
    agents.waiting[0].question.heard += SECOND * 60;
    assert_eq!(agents.gone(60.), [1]);
    assert_eq!(agents.shown(66.), [[1]]);
}

#[test]
fn the_setting_takes_the_alerts_away() {
    let mut agents = Agents::new();
    agents.asks(1, 0);
    assert_eq!(agents.shown(6.), [[1]]);
    agents.asks(2, 6);
    agents.is_on = false;
    assert_eq!(agents.gone(20.), [1]);
    agents.is_on = true;
    assert_eq!(agents.shown(30.), [[2]], "nobody has heard of this one");
}

#[test]
fn it_says_when_to_look_again() {
    let mut agents = Agents::new();
    let next = |agents: &mut Agents, second| {
        let start = agents.start;
        let next = agents.at(second, |alerts, now| alerts.next(now));
        next.map(|next| (next - start).as_secs())
    };
    assert_eq!(next(&mut agents, 0.), None);
    agents.asks(1, 0);
    agents.asks(2, 3);
    agents.asks(3, 1).question.is_new = false;
    agents.asks(4, 1).is_answered = true;
    assert_eq!(next(&mut agents, 1.), Some(6));
    agents.shown(6.);
    assert_eq!(next(&mut agents, 6.), Some(9));
    // Nothing is left to wait for: the window decides.
    agents.is_window_active = true;
    agents.shown(9.);
    assert_eq!(next(&mut agents, 9.), None);
}

#[test]
fn a_click_ends_an_alert() {
    let mut agents = Agents::new();
    agents.asks(1, 0);
    agents.shown(6.);
    assert_eq!(agents.alerts.clicked(7), None);
    let clicked = agents.alerts.clicked(1).unwrap();
    assert_eq!(tabs(&clicked), [1]);
    assert_eq!(agents.alerts.clicked(1), None);
    assert!(agents.shown(20.).is_empty(), "the agent still waits");
    agents.is_over(1);
    assert!(agents.gone(21.).is_empty());
}
