//! Reading the passwords can take hours, and it stops when it is told to.

use std::collections::HashSet;
use std::num::NonZero;
use std::sync::Mutex;
use std::thread;
use std::time::Instant;

use mrx_import::{Cancelled, ConfCons, Contents, FileKey};

use crate::sample::{content, ssh, xml_with};
use crate::seal::{DEFAULT, root, seal, seal_with};

fn read(iterations: u32, password: &str, count: usize) -> (Contents, FileKey) {
    let server = |number: usize| ssh(&number.to_string()).with("Password", password);
    let items: Vec<_> = (0..count).map(server).collect();
    let file = xml_with("2.9", &root(DEFAULT, iterations, false), &content(&items));
    let file = ConfCons::open(file.as_bytes()).ok().unwrap();
    let key = file.key(None).ok().unwrap();
    (file.contents(None).ok().unwrap(), key)
}

fn saved(contents: &Contents) -> usize {
    let nodes = contents.import.nodes.iter();
    nodes.filter(|node| node.password.is_some()).count()
}

#[test]
fn every_step_is_told_in_order() {
    let (mut contents, key) = read(1000, &seal("Test-Pass-1", DEFAULT), 40);
    let told = Mutex::new(Vec::new());
    let go_on = |done, all| {
        told.lock().unwrap().push((done, all));
        true
    };
    contents.read_passwords(&key, &go_on).unwrap();
    assert_eq!(saved(&contents), 40);
    let expected: Vec<_> = (0..=40).map(|done| (done, 40)).collect();
    assert_eq!(told.into_inner().unwrap(), expected);
}

/// With all of them at work the window stands still, and a screen reader gets no answer.
#[test]
fn one_processor_stays_free() {
    let processors = thread::available_parallelism().map_or(1, NonZero::get);
    let (mut contents, key) = read(1000, &seal("Test-Pass-1", DEFAULT), 2000);
    let threads = Mutex::new(HashSet::new());
    let go_on = |_, _| {
        threads.lock().unwrap().insert(thread::current().id());
        true
    };
    contents.read_passwords(&key, &go_on).unwrap();
    let threads = threads.into_inner().unwrap().len();
    assert!(threads <= processors.saturating_sub(1).max(1), "{threads}");
}

#[test]
fn nothing_comes_after_a_cancel() {
    let (mut contents, key) = read(1000, &seal("one\ntwo", DEFAULT), 40);
    for last in [0, 3] {
        let told = Mutex::new(0);
        let go_on = |done, _| {
            *told.lock().unwrap() += 1;
            done < last
        };
        let result = contents.read_passwords(&key, &go_on);
        assert_eq!(result, Err(Cancelled));
        assert_eq!(told.into_inner().unwrap(), last + 1);
        assert_eq!(saved(&contents), 0);
        assert!(contents.notes.is_empty());
    }
}

/// With the most iterations that are read, all of them would take the time of many.
#[test]
fn cancel_waits_only_for_the_passwords_in_work() {
    let password = seal_with(b"Test-Pass-1", DEFAULT, 1_000_000);
    let begin = Instant::now();
    let (mut contents, key) = read(1_000_000, &password, 2000);
    // Making the file and trying the password: at least two of them.
    let some = begin.elapsed();
    let begin = Instant::now();
    let result = contents.read_passwords(&key, &|done, _| done < 1);
    assert_eq!(result, Err(Cancelled));
    assert!(begin.elapsed() < some * 5);
}
