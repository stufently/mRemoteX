use std::time::Duration;

use super::aside::time;
use super::*;

#[test]
fn time_in_a_name() {
    for (seconds, text) in [
        (0, "1970-01-01_00-00-00"),
        (951_782_399, "2000-02-28_23-59-59"),
        (951_782_400, "2000-02-29_00-00-00"),
        (1_767_225_599, "2025-12-31_23-59-59"),
        (1_772_323_200, "2026-03-01_00-00-00"),
        (4_107_542_400, "2100-03-01_00-00-00"),
    ] {
        assert_eq!(time(Duration::from_secs(seconds)), text);
    }
}

/// A thread of its own will write.
#[test]
fn the_store_can_go_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Opened>();
    is_send::<Part>();
    is_send::<StoreError>();
}
