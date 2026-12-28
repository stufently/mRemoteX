//! The delays of one tab.

use mrx_tmux::retry::{Decision, Failure, Retry};

use super::Clock;

#[test]
fn the_delays_grow_to_half_a_minute() {
    let clock = Clock::new();
    let mut retry = Retry::default();
    let mut now = 0;
    for delay in [1, 2, 5, 10, 30, 30, 30] {
        let decision = retry.failed(Failure::Network, clock.at(now));
        assert_eq!(decision, Decision::At(clock.at(now + delay)));
        now += delay;
    }
}

#[test]
fn only_a_minute_of_connection_begins_anew() {
    for (lived, delay) in [(30, 5), (59, 5), (60, 1), (3600, 1)] {
        let clock = Clock::new();
        let mut retry = Retry::default();
        retry.failed(Failure::Network, clock.at(0));
        retry.failed(Failure::Network, clock.at(0));
        retry.connected(clock.at(100));
        let end = 100 + lived;
        let decision = retry.failed(Failure::Network, clock.at(end));
        assert_eq!(decision, Decision::At(clock.at(end + delay)), "{lived}");
        // The time without a connection does not count.
        let decision = retry.failed(Failure::Network, clock.at(end + 100));
        let next = if delay == 1 { 2 } else { 10 };
        assert_eq!(decision, Decision::At(clock.at(end + 100 + next)));
    }
}

#[test]
fn a_minute_after_the_end_begins_nothing_anew() {
    let clock = Clock::new();
    let mut retry = Retry::default();
    retry.failed(Failure::Network, clock.at(0));
    retry.connected(clock.at(10));
    retry.ended(clock.at(20));
    // A person has connected again.
    retry.connected(clock.at(3600));
    let decision = retry.failed(Failure::Network, clock.at(3601));
    assert_eq!(decision, Decision::At(clock.at(3603)));
}

#[test]
fn a_failed_login_is_not_tried_again() {
    let clock = Clock::new();
    let mut retry = Retry::default();
    assert_eq!(retry.failed(Failure::Login, clock.at(0)), Decision::Stop);
    // A person has begun again.
    let decision = retry.failed(Failure::Network, clock.at(5));
    assert_eq!(decision, Decision::At(clock.at(6)));
}

/// The clock of an event can be older than the one before.
#[test]
fn time_that_goes_back_is_no_panic() {
    let clock = Clock::new();
    let mut retry = Retry::default();
    retry.connected(clock.at(100));
    let decision = retry.failed(Failure::Network, clock.at(0));
    assert_eq!(decision, Decision::At(clock.at(1)));
}
