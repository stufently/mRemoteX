//! What is remembered of finished turns.

use mrx_agent::{PaneId, Seen, Stamp};

fn pane(pane: u32) -> PaneId {
    PaneId {
        server: serde_json::from_str("\"00000000-0000-4000-8000-000000000001\"").unwrap(),
        server_pid: 812,
        server_start: 1_798_300_000,
        pane,
    }
}

fn stamp(number: u64) -> Stamp {
    Stamp::new(&format!("{:019}", 1_798_300_000_000_000_000 + number)).unwrap()
}

#[test]
fn only_that_very_end_in_that_very_pane_is_seen() {
    let mut seen = Seen::default();
    seen.remember(pane(4), stamp(2));
    assert!(seen.has(&pane(4), &stamp(2)));
    // The clock of the server can go back, so an older one can be new.
    assert!(!seen.has(&pane(4), &stamp(1)));
    assert!(!seen.has(&pane(4), &stamp(3)));
    let server = serde_json::from_str("\"00000000-0000-4000-8000-000000000002\"").unwrap();
    for other in [
        pane(5),
        PaneId { server, ..pane(4) },
        PaneId {
            server_pid: 813,
            ..pane(4)
        },
        PaneId {
            server_start: 1_798_300_001,
            ..pane(4)
        },
    ] {
        assert!(!seen.has(&other, &stamp(2)), "{other:?}");
    }
}

#[test]
fn a_pane_has_one_entry() {
    let mut seen = Seen::default();
    seen.remember(pane(4), stamp(2));
    // The clock of the server can go back.
    seen.remember(pane(4), stamp(1));
    assert!(seen.has(&pane(4), &stamp(1)));
    assert!(!seen.has(&pane(4), &stamp(2)));
    assert_eq!(seen.iter().count(), 1);
}

#[test]
fn the_oldest_of_too_many_goes() {
    let mut seen = Seen::default();
    for number in 0..1000 {
        seen.remember(pane(number), stamp(1));
    }
    // Not the oldest one any more.
    seen.remember(pane(0), stamp(2));
    assert_eq!(seen.iter().count(), 1000);
    seen.remember(pane(1000), stamp(1));
    assert_eq!(seen.iter().count(), 1000);
    assert!(!seen.has(&pane(1), &stamp(1)));
    for (number, at) in [(0, 2), (2, 1), (1000, 1)] {
        assert!(seen.has(&pane(number), &stamp(at)), "{number}");
    }
}

#[test]
fn a_deleted_server_does_not_stay() {
    let server = serde_json::from_str("\"00000000-0000-4000-8000-000000000002\"").unwrap();
    let (first, other) = (pane(4), PaneId { server, ..pane(4) });
    let mut seen = Seen::default();
    seen.remember(first, stamp(1));
    seen.remember(other, stamp(1));
    seen.retain_servers(|id| id == server);
    assert!(!seen.has(&first, &stamp(1)) && seen.has(&other, &stamp(1)));
}
