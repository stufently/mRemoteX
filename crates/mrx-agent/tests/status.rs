//! The order of the states, stamps and what `Debug` says.

use mrx_agent::{Raw, Reason, Shown, Source, Stamp, Status, summary};
use mrx_core::Agent;

const ORDER: [Status; 6] = [
    Status::NeedsInput(None),
    Status::Error,
    Status::Working,
    Status::Done,
    Status::Idle,
    Status::Unknown,
];

fn shown(status: Status, guess: bool) -> Shown {
    Shown {
        agent: Agent::Claude,
        status,
        guess,
        message: None,
    }
}

#[test]
fn the_more_important_status_wins_even_as_a_guess() {
    for (place, first) in ORDER.into_iter().enumerate() {
        for second in &ORDER[place + 1..] {
            let pair = [shown(first, true), shown(*second, false)];
            assert_eq!(summary(pair.iter()), Some((first, true)));
            assert_eq!(summary(pair.iter().rev()), Some((first, true)));
        }
    }
    assert_eq!(summary([].iter()), None);
}

#[test]
fn a_confirmed_status_wins_over_the_same_guess() {
    let permission = Status::NeedsInput(Some(Reason::Permission));
    let auth = Status::NeedsInput(Some(Reason::Auth));
    let same = ORDER.map(|status| (status, status));
    // The reason must not weigh more than the confirmation.
    let reasons = [(permission, auth), (auth, permission)];
    for (guess, confirmed) in same.into_iter().chain(reasons) {
        let pair = [shown(guess, true), shown(confirmed, false)];
        assert_eq!(summary(pair.iter()), Some((confirmed, false)));
        assert_eq!(summary(pair.iter().rev()), Some((confirmed, false)));
    }
}

#[test]
fn a_stamp_has_nineteen_digits() {
    let good = Stamp::new("1798300000000000001").unwrap();
    assert_eq!(good.as_str(), "1798300000000000001");
    assert!(good > Stamp::new("1798300000000000000").unwrap());
    for bad in [
        "",
        "179830000000000000",
        "17983000000000000000",
        "+798300000000000000",
        "179830000000000000x",
        "17983000000000000٣",
    ] {
        assert_eq!(Stamp::new(bad), None, "{bad}");
    }
}

#[test]
fn debug_does_not_show_the_message() {
    let message = Some("rm -rf hunter2".to_owned());
    let raw = Raw {
        source: Source::Tab,
        status: Status::Working,
        maybe: false,
        stamp: None,
        message: message.clone(),
    };
    let shown = Shown {
        message,
        ..shown(Status::Working, false)
    };
    for text in [format!("{raw:?}"), format!("{shown:?}")] {
        assert!(
            text.contains("Working") && !text.contains("hunter2"),
            "{text}"
        );
    }
}
