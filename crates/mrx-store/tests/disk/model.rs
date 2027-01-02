//! `FailingDisk` itself: the tests of the store rely on it.

use std::collections::BTreeSet;

use super::*;

#[test]
fn a_lost_rename_stays_lost_until_its_name_is_needed() {
    let start = || FailingDisk::new([("a", OLD.to_vec())]).without_dir_sync();
    let mut disk = start().lose([1]);
    disk.write_new("a", NEW).unwrap();
    disk.rename("a.new", "a").unwrap();
    disk.sync_dir().unwrap();
    assert_eq!(disk.files(), expected(&[("a", NEW)]));
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("a", OLD), ("a.new", NEW)]));

    disk.write_new("a", OLDER).unwrap();
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("a", NEW), ("a.new", OLDER)]));

    // Both are lost: the old data is back, although it was erased under this name.
    let mut disk = start().lose([1, 2]);
    disk.write_new("a", NEW).unwrap();
    disk.rename("a.new", "a").unwrap();
    disk.erase("a").unwrap();
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("a", OLD), ("a.new", b"")]));
}

#[test]
fn nothing_works_after_a_stop() {
    let mut disk = FailingDisk::new([("a", OLD.to_vec())]).stop_after(0);
    assert!(disk.write_new("b", NEW).is_err());
    assert!(disk.write_new("c", NEW).is_err());
    assert!(disk.rename("a", "d").is_err());
    assert!(disk.erase("a").is_err());
    assert!(disk.read("a").is_err());
    let left = expected(&[("a", OLD), ("b.new", &NEW[..NEW.len() / 2])]);
    assert_eq!(disk.after_power_loss().files(), left);
}

/// One run shows every stop: the tests of a power loss look only at that.
#[test]
fn a_moment_is_what_a_stop_leaves() {
    let before = FailingDisk::new([("connections.json", OLD.to_vec()), ("x", OLD.to_vec())]);
    let run = |disk: &mut FailingDisk| {
        let _ = replace(disk, TREE, NEW);
        let _ = disk.erase("x");
        let _ = disk.rename("y", "z");
    };
    for before in [before.clone(), before.without_dir_sync()] {
        let mut recorded = before.clone().recording();
        run(&mut recorded);
        let moments = recorded.moments();
        assert_eq!(moments.len(), recorded.operations() + 1);
        for (stop, moment) in moments.into_iter().enumerate() {
            let can_be_lost = moment.can_be_lost();
            for lost in (0..moment.operations()).map(Some).chain([None]) {
                let mut stopped = before.clone().stop_after(stop).lose(lost);
                run(&mut stopped);
                let moment = moment.clone().lose(lost);
                let (after, expected) = (moment.after_power_loss(), stopped.after_power_loss());
                assert_eq!(moment.files(), stopped.files(), "stop {stop}");
                assert_eq!(
                    after.files(),
                    expected.files(),
                    "stop {stop}, lost {lost:?}"
                );
                // To lose another operation changes nothing.
                if lost.is_some_and(|lost| !can_be_lost.contains(&lost)) {
                    assert_eq!(after.files(), moment.files(), "stop {stop}, lost {lost:?}");
                }
            }
        }
    }
}

/// Two files cannot both be there if one of them was moved over the other.
#[test]
fn a_rename_that_reached_the_disk_takes_the_earlier_ones_with_it() {
    let disk = FailingDisk::new([("a", OLD.to_vec())]).without_dir_sync();
    let mut disk = disk.lose([1, 2]);
    disk.write_new("a", NEW).unwrap();
    disk.rename("a.new", "a").unwrap();
    disk.rename("a", "locked").unwrap();
    disk.write_new("a", OLDER).unwrap();
    let after = disk.after_power_loss();
    let left = expected(&[("a", NEW), ("a.new", OLDER)]);
    assert_eq!(after.files(), left);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    /// Writes "a.new".
    Write,
    Rename(&'static str, &'static str),
    Erase(&'static str),
    Sync,
}

const NAMES: [&str; 3] = ["a", "a.new", "locked"];

type Names = BTreeMap<&'static str, usize>;

/// Does the operation with number `number`. The names it has used; none if it did nothing.
fn step(op: Op, number: usize, names: &mut Names) -> Vec<&'static str> {
    match op {
        Op::Write => {
            names.insert("a.new", number + 1);
            vec!["a.new"]
        }
        Op::Rename(from, to) => names.remove(from).map_or(vec![], |file| {
            names.insert(to, file);
            vec![from, to]
        }),
        Op::Erase(name) => names.remove(name).map_or(vec![], |_| vec![name]),
        Op::Sync => vec![],
    }
}

/// What a disk can hold that does the operations in order: all that were not lost, and as
/// few of the lost ones as possible. An operation needs all earlier ones with its names,
/// and a sync needs all earlier ones.
fn reference(ops: &[Op], lost: usize) -> BTreeMap<String, Vec<u8>> {
    let mut names = Names::from([("a", 0)]);
    let mut erased = BTreeSet::new();
    let mut used = Vec::new();
    for (number, &op) in ops.iter().enumerate() {
        if let Op::Erase(name) = op {
            erased.extend(names.get(name).copied());
        }
        used.push(step(op, number, &mut names));
    }

    let has = |set: usize, number: usize| set >> number & 1 == 1;
    let needs = |later: usize, earlier: usize| {
        ops[later] == Op::Sync || used[earlier].iter().any(|name| used[later].contains(name))
    };
    let possible = |&done: &usize| {
        (0..ops.len()).all(|number| {
            let complete = || (0..number).all(|n| has(done, n) || !needs(number, n));
            if has(done, number) {
                complete()
            } else {
                has(lost, number)
            }
        })
    };
    let done = (0..1_usize << ops.len()).filter(possible);
    let done = done.min_by_key(|done| done.count_ones()).unwrap();

    let mut names = Names::from([("a", 0)]);
    for (number, &op) in ops.iter().enumerate() {
        // What did nothing for the program does nothing here either.
        if has(done, number) && !used[number].is_empty() {
            step(op, number, &mut names);
        }
    }
    let content = |file| match file {
        file if erased.contains(&file) => Vec::new(),
        file => file.to_string().into_bytes(),
    };
    let files = names.into_iter();
    files
        .map(|(name, file)| (name.to_owned(), content(file)))
        .collect()
}

fn failing(ops: &[Op], lost: usize) -> BTreeMap<String, Vec<u8>> {
    let lost = (0..ops.len()).filter(|number| lost >> number & 1 == 1);
    let mut disk = FailingDisk::new([("a", b"0".to_vec())]).lose(lost);
    for (number, &op) in ops.iter().enumerate() {
        // A rename without a file fails, here as there.
        let _ = match op {
            Op::Write => disk.write_new("a", (number + 1).to_string().as_bytes()),
            Op::Rename(from, to) => disk.rename(from, to),
            Op::Erase(name) => disk.erase(name).map(|_| ()),
            Op::Sync => disk.sync_dir(),
        };
    }
    disk.after_power_loss().files()
}

/// All sequences of four operations, with every combination of lost ones.
#[test]
fn the_model_is_what_operations_in_order_can_leave() {
    let mut all = vec![Op::Write, Op::Sync];
    for from in NAMES {
        all.push(Op::Erase(from));
        let others = NAMES.into_iter().filter(|&to| to != from);
        all.extend(others.map(|to| Op::Rename(from, to)));
    }
    let count = all.len();
    for sequence in 0..count.pow(4) {
        let ops: [Op; 4] =
            std::array::from_fn(|place| all[sequence / count.pow(place as u32) % count]);
        for lost in 0..1_usize << ops.len() {
            let can_be_lost =
                |(n, op): (usize, &Op)| lost >> n & 1 == 0 || !matches!(op, Op::Write | Op::Sync);
            if ops.iter().enumerate().all(can_be_lost) {
                let context = format!("{ops:?}, lost {lost:04b}");
                assert_eq!(failing(&ops, lost), reference(&ops, lost), "{context}");
            }
        }
    }
}
