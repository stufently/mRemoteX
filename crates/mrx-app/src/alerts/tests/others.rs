//! The end of an agent, and messages of programs.

use super::*;

#[test]
fn an_end_calls_once() {
    type Change = fn(&mut Agents);
    let cases: [(&str, Change, usize); 5] = [
        ("nobody sees it", |_| {}, 1),
        ("it is on the screen", |agents| agents.look_at(1), 0),
        ("it is old", |agents| agents.ended[0].end.is_new = false, 0),
        ("all are off", |agents| agents.wanted = NONE, 0),
        ("these are off", |agents| agents.wanted.ended = false, 0),
    ];
    for (why, change, expected) in cases {
        let mut agents = Agents::new();
        agents.ends(1, 0);
        change(&mut agents);
        assert_eq!(agents.shown(0.).len(), expected, "{why}");
        // It is no news any more, whatever changes now.
        (agents.looked_at, agents.wanted) = (Vec::new(), ALL);
        assert!(agents.shown(1.).is_empty(), "{why}");
        agents.ends(1, 9);
        assert_eq!(agents.at(9., Alerts::decide).show.len(), 1, "{why}: again");
    }
}

/// A program can say that it has finished, or failed, ten times in a second.
#[test]
fn a_place_shows_one_end_at_a_time() {
    let mut agents = Agents::new();
    let mut shown = Vec::new();
    for tenth in 0..60 {
        let heard = agents.start + SECOND * tenth / 10;
        let end = agents.ends(1, 0);
        (end.heard, end.has_failed) = (heard, tenth % 2 == 1);
        if tenth == 20 {
            agents.ends(2, 2);
        }
        let decision = agents.at(tenth as f32 / 10., Alerts::decide);
        shown.extend(decision.show.iter().map(|alert| (tenth, tabs(alert))));
    }
    let expected = [(0, vec![1]), (20, vec![2]), (50, vec![1])];
    assert_eq!(shown, expected, "another tab has its own pause");
    let next = agents.at(6., |alerts, now| alerts.next(now));
    assert_eq!(next, Some(agents.start + SECOND * 10));
    let last = agents.at(10., Alerts::decide).show;
    let News::Agents(about) = &last[0].news else {
        panic!("{last:?}");
    };
    assert_eq!(about[0].kind, Kind::Ended { has_failed: true });
    assert_eq!(agents.at(10., |alerts, now| alerts.next(now)), None);
}

#[test]
fn an_end_that_is_no_news_takes_its_alert_away() {
    type Change = fn(&mut Agents);
    let cases: [(&str, Change); 3] = [
        ("it works again", |agents| agents.is_over(1)),
        ("somebody looks at it", |agents| agents.look_at(1)),
        ("the setting", |agents| agents.wanted.ended = false),
    ];
    for (why, change) in cases {
        let mut agents = Agents::new();
        agents.ends(1, 0);
        agents.asks(2, 0);
        assert_eq!(agents.shown(6.).len(), 2);
        change(&mut agents);
        let end = [2];
        assert_eq!(agents.gone(7.), end, "{why}: the question stays");
    }
}

/// Each change of an agent asks for a decision, and an old end can stay for hours.
#[test]
fn an_old_end_is_kept_once() {
    let mut agents = Agents::new();
    agents.ends(1, 0).is_new = false;
    for second in 0..9 {
        agents.shown(second as f32);
    }
    assert_eq!(agents.alerts.told.len(), 1);
}

#[test]
fn ends_and_questions_do_not_mix() {
    let mut agents = Agents::new();
    for tab in 1..=4 {
        agents.ends(tab, 6);
        agents.asks(tab + 4, 0);
    }
    assert_eq!(agents.shown(6.), [[5, 6, 7, 8], [1, 2, 3, 4]]);
}

#[test]
fn a_message_calls_only_from_a_tab_that_may_speak() {
    type Change = fn(&mut Agents);
    let cases: [(&str, Change, usize); 5] = [
        ("nobody sees the tab", |_| {}, 1),
        ("it is on the screen", |agents| agents.look_at(1), 0),
        (
            "its agent speaks",
            |agents| agents.speaking = vec![program(2)],
            0,
        ),
        ("all are off", |agents| agents.wanted = NONE, 0),
        ("these are off", |agents| agents.wanted.messages = false, 0),
    ];
    for (why, change, expected) in cases {
        let mut agents = Agents::new();
        agents.speaking = vec![program(1)];
        agents.alerts.message(program(1));
        change(&mut agents);
        assert_eq!(agents.shown(0.).len(), expected, "{why}");
        // Nobody hears of it later.
        (agents.looked_at, agents.speaking, agents.wanted) = (Vec::new(), vec![program(1)], ALL);
        assert!(agents.shown(60.).is_empty(), "{why}");

        // The same takes one away that is there.
        let mut agents = Agents::new();
        agents.speaking = vec![program(1)];
        agents.alerts.message(program(1));
        agents.shown(0.);
        change(&mut agents);
        assert_eq!(agents.gone(1.).len(), 1 - expected, "{why}");
    }
}

#[test]
fn a_tab_shows_one_message_at_a_time() {
    let mut agents = Agents::new();
    agents.speaking = vec![program(1), program(2)];
    agents.alerts.message(program(1));
    assert_eq!(agents.shown(0.), [[1]]);
    agents.alerts.message(program(1));
    assert!(agents.shown(1.).is_empty());
    agents.alerts.message(program(1));
    agents.alerts.message(program(2));
    assert_eq!(agents.shown(2.), [[2]], "another tab has its own pause");
    let start = agents.start;
    let next = agents.at(2., |alerts, now| alerts.next(now));
    assert_eq!(next, Some(start + SECOND * 5));
    let decision = agents.at(5., Alerts::decide);
    assert_eq!(decision.take_away, [1], "the newer one takes its place");
    assert_eq!(tabs(&decision.show[0]), [1]);
    assert_eq!(agents.at(5., |alerts, now| alerts.next(now)), None);
}
