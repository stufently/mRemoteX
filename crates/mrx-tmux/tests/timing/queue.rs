//! Who connects next.

use mrx_tmux::queue::Queue;
use mrx_tmux::retry::Failure::{Login, Network};

type Tabs = Queue<u32, &'static str>;

fn queue(tabs: &[(u32, &'static str)]) -> Tabs {
    let mut queue = Tabs::default();
    for &(tab, server) in tabs {
        queue.want(tab, server);
    }
    queue
}

#[test]
fn no_more_than_four_connect_at_a_time() {
    let mut queue = queue(&[(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e"), (6, "f")]);
    assert_eq!(queue.start(), [1, 2, 3, 4]);
    assert!(queue.start().is_empty());
    // An answer to a question can take long. The place stays taken.
    assert!(queue.saved_refused(1).is_empty());
    assert!(queue.start().is_empty());
    queue.logged_in(3);
    assert_eq!(queue.start(), [5]);
    assert!(queue.failed(1, Network).is_empty());
    assert_eq!(queue.start(), [6]);
}

#[test]
fn one_server_is_asked_by_one_tab() {
    let mut queue = queue(&[(1, "a"), (2, "a"), (3, "a"), (4, "b"), (5, "b")]);
    assert_eq!(queue.start(), [1, 4]);
    queue.logged_in(1);
    assert_eq!(queue.start(), [2]);
    // The server did not answer: that says nothing about the password.
    assert!(queue.failed(2, Network).is_empty());
    assert_eq!(queue.start(), [3]);
    queue.want(2, "a");
    assert!(queue.start().is_empty());
    queue.logged_in(3);
    assert_eq!(queue.start(), [2]);
}

#[test]
fn a_failed_login_stops_the_server() {
    let mut queue = queue(&[(1, "a"), (2, "a"), (3, "a"), (4, "b"), (5, "b"), (6, "a")]);
    assert_eq!(queue.start(), [1, 4]);
    // This one counts down to its next try.
    queue.failed(1, Network);
    assert_eq!(queue.start(), [2]);
    let mut stopped = queue.failed(2, Login);
    stopped.sort_unstable();
    assert_eq!(stopped, [1, 3, 6]);
    assert!(queue.start().is_empty());
    queue.logged_in(4);
    assert_eq!(queue.start(), [5]);
    // A person tries again.
    queue.want(3, "a");
    assert_eq!(queue.start(), [3]);
}

#[test]
fn a_tab_that_is_logged_in_is_not_stopped() {
    let mut queue = queue(&[(1, "a"), (2, "a")]);
    queue.start();
    queue.logged_in(1);
    assert_eq!(queue.start(), [2]);
    assert!(queue.failed(2, Login).is_empty());
    assert!(queue.failed(1, Network).is_empty());
    queue.want(1, "a");
    assert_eq!(queue.start(), [1]);
}

#[test]
fn a_closed_tab_leaves_its_place() {
    let mut queue = queue(&[(1, "a"), (2, "a"), (3, "a")]);
    queue.drop(2);
    assert_eq!(queue.start(), [1]);
    queue.drop(1);
    assert_eq!(queue.start(), [3]);
    // Late words about it.
    queue.logged_in(1);
    assert!(queue.failed(1, Login).is_empty());
    assert!(queue.saved_refused(1).is_empty());
    assert!(queue.may_send_saved(&"a"));
}

#[test]
fn a_refused_password_is_sent_once() {
    let mut queue = queue(&[(1, "a"), (2, "a"), (3, "b"), (4, "a")]);
    assert_eq!(queue.start(), [1, 3]);
    assert!(queue.may_send_saved(&"a"));
    assert_eq!(queue.saved_refused(1), [2, 4]);
    // A person has typed the right one and not saved it.
    queue.logged_in(1);
    assert!(!queue.may_send_saved(&"a"));
    assert!(queue.may_send_saved(&"b"));
    assert!(queue.start().is_empty());
    // The connection is lost: this tab may ask again.
    assert!(queue.failed(1, Network).is_empty());
    queue.want(1, "a");
    assert_eq!(queue.start(), [1]);
    assert!(!queue.may_send_saved(&"a"));
    queue.saved_changed("a");
    assert!(queue.may_send_saved(&"a"));
}

/// The login that is on its way still has the old password.
#[test]
fn a_late_refusal_does_not_forbid_the_new_password() {
    let mut queue = queue(&[(1, "a"), (2, "a"), (3, "b"), (4, "b")]);
    assert_eq!(queue.start(), [1, 3]);
    queue.saved_changed("a");
    assert!(queue.saved_refused(1).is_empty());
    assert!(queue.may_send_saved(&"a"));
    // Another server has its old password.
    assert_eq!(queue.saved_refused(3), [4]);
    assert!(!queue.may_send_saved(&"b"));

    // The next tries have the new one, by themselves or by a person.
    queue.failed(1, Network);
    assert_eq!(queue.start(), [2]);
    queue.logged_in(2);
    queue.want(1, "a");
    queue.want(5, "a");
    assert_eq!(queue.start(), [1]);
    assert_eq!(queue.saved_refused(1), [5]);
    assert!(!queue.may_send_saved(&"a"));
    queue.saved_changed("a");
    assert!(!queue.may_send_saved(&"b"), "nobody has saved another one");
    queue.started(1, "a");
    queue.saved_refused(1);
    assert!(!queue.may_send_saved(&"a"));
}

#[test]
fn a_person_does_not_wait_but_takes_a_place() {
    let mut queue = queue(&[(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "d")]);
    queue.started(5, "d");
    // 4 waits for the login of 5 at the same server.
    assert_eq!(queue.start(), [1, 2, 3]);
    queue.started(6, "a");
    assert!(queue.failed(6, Login).is_empty());
    // It was on its way when the password turned out wrong.
    assert_eq!(queue.failed(1, Network), [1]);
    assert_eq!(queue.failed(5, Login), [4]);
}

/// A person looks at a tab that waits, and nobody can see the question before it.
#[test]
fn a_tab_gives_way_to_the_one_on_the_screen() {
    let servers = ["a", "a", "a", "b", "c", "d", "e"];
    let tabs: Vec<_> = (1..).zip(servers).collect();
    let mut queue = queue(&tabs);
    assert_eq!(queue.start(), [1, 4, 5, 6]);
    assert_eq!(queue.before(&3), [1]);
    assert_eq!(queue.before(&7), [1, 4, 5, 6]);
    for nobody in [1, 4, 8] {
        assert!(queue.before(&nobody).is_empty(), "{nobody}");
    }
    queue.give_way(&1, &3);
    assert_eq!(queue.start(), [3]);
    assert_eq!(queue.before(&1), [3]);
    for (done, next) in [(3, 2), (2, 7), (7, 1)] {
        queue.logged_in(done);
        assert_eq!(queue.start(), [next]);
    }
    // One that another failure has made the last does not wait again.
    queue.want(2, "a");
    queue.started(9, "a");
    assert_eq!(queue.failed(9, Login), [2]);
    queue.want(2, "a");
    assert!(queue.before(&2).is_empty());
    queue.want(8, "f");
    assert_eq!(queue.before(&8), [4, 5, 6]);
    // With a free place its turn comes without that.
    queue.logged_in(4);
    assert!(queue.before(&8).is_empty());
}

/// A word about the last try of a tab must not take away the next one.
#[test]
fn a_late_word_leaves_a_waiting_tab_in_the_queue() {
    let mut queue = queue(&[(1, "a"), (2, "a")]);
    queue.start();
    queue.logged_in(2);
    assert!(queue.failed(2, Network).is_empty());
    queue.logged_in(1);
    assert_eq!(queue.start(), [2]);
    // It connects already.
    queue.want(2, "a");
    assert!(queue.start().is_empty());
    // The address of a waiting tab changes, its turn does not.
    queue.want(3, "a");
    queue.want(4, "b");
    queue.want(3, "b");
    assert_eq!(queue.start(), [3]);
}
