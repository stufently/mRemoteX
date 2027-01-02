//! The answer to a conflict, with a stop and a power loss at every step.

use super::losses::{everywhere, next, two_documents, vault_of};
use super::*;
use mrx_store::{Keep, UnlockFailure};

struct Conflict {
    before: FailingDisk,
    in_vault: Document,
    in_files: Document,
}

/// An old vault next to newer open files. Both have a previous copy.
fn conflicting() -> Conflict {
    let (in_vault, in_files) = two_documents();
    let mut files = saved(&[&in_vault, &in_files]).files();
    for name in [
        "known_hosts.json.bak",
        "secrets.mrx.bak",
        "session.json.bak",
    ] {
        files.remove(name);
    }
    files.extend(vault_of(&[&in_vault]).files());
    Conflict {
        before: FailingDisk::new(files),
        in_vault,
        in_files,
    }
}

struct Finished {
    read: Document,
    is_vault: bool,
    /// `keep` has counted. Without that the other answer does the same.
    was_asked: bool,
}

/// Answers until the folder is open.
fn finish(disk: &FailingDisk, keep: Keep, context: &str) -> Finished {
    let finished = |read, is_vault, was_asked| Finished {
        read,
        is_vault,
        was_asked,
    };
    let mut waiting = match next(disk).1 {
        Opened::Ready(_, read, _) => return finished(read, false, false),
        opened => locked(opened),
    };
    if waiting.damage().is_some() {
        waiting = locked(waiting.use_previous_copy().expect(context));
    }
    match waiting.unlock(&MASTER.into()) {
        Ok((_, read, _)) => finished(read, true, false),
        Err((waiting, UnlockFailure::Conflict { .. })) => {
            let answer = waiting.resolve(&MASTER.into(), keep).ok().expect(context);
            let (store, read, _) = ready(answer);
            finished(read, store.has_master_password(), true)
        }
        Err((_, failure)) => panic!("{context}: {failure:?}"),
    }
}

#[test]
fn a_stopped_answer_loses_nothing() {
    let Conflict {
        before,
        in_vault,
        in_files,
    } = conflicting();
    let originals = before.files();
    for keep in [Keep::OpenFiles, Keep::Vault] {
        let act = |opened| {
            let _ = conflict(opened).resolve(&MASTER.into(), keep);
        };
        everywhere(&before, start, act, |disk, case| {
            let context = &format!("{keep:?}, {}", case.text);
            // What was not chosen, and its previous copy.
            for (name, content) in &originals {
                if name.starts_with("vault") == (keep == Keep::OpenFiles) {
                    assert!(has(&disk, content), "{context}: {name}");
                }
            }
            for again in [Keep::OpenFiles, Keep::Vault] {
                let end = finish(&disk, again, context);
                // Never a part of one of them.
                let expected = if end.is_vault { &in_vault } else { &in_files };
                assert!(end.read == *expected, "{context}, then {again:?}");
                if again == keep || !end.was_asked || case.finished && case.nothing_lost {
                    let is_right = end.is_vault == (keep == Keep::Vault);
                    assert!(is_right, "{context}, then {again:?}");
                }
                if !end.was_asked {
                    break;
                }
            }
        });
    }
}

/// The same window asks again after one or two errors, and the same answer finishes it.
/// Nothing is lost, whatever the errors were.
#[test]
fn an_answer_works_after_errors() {
    let Conflict {
        before,
        in_vault,
        in_files,
    } = conflicting();
    for keep in [Keep::OpenFiles, Keep::Vault] {
        let open = |disk: &Shared| conflict(start(disk));
        let answer = |waiting: Box<mrx_store::LockedStore>| waiting.resolve(&MASTER.into(), keep);
        let (first, end) = operations(&before, open, |waiting| {
            assert!(answer(waiting).is_ok());
        });
        for a in first..end {
            let (_, ended) = operations(&before.clone().fail([a]), open, |waiting| {
                let _ = answer(waiting);
            });
            for b in second(a, ended, end) {
                let context = format!("{keep:?}, failed {a} and {b}");
                let disk = share(before.clone().fail([a, b]));
                let mut result = answer(open(&disk));
                // After an error the folder is asked about again first.
                for _ in 0..4 {
                    result = result.or_else(|(waiting, _)| answer(waiting));
                }
                let (store, read, _) = ready(result.ok().expect(&context));
                let is_vault = keep == Keep::Vault;
                assert_eq!(store.has_master_password(), is_vault, "{context}");
                let expected = if is_vault { &in_vault } else { &in_files };
                assert!(read == *expected, "{context}");
                let after = look(&disk);
                assert!(
                    finish(&after, keep, &context).read == *expected,
                    "{context}"
                );
                let others = before.files().into_iter();
                let others = others.filter(|(name, _)| name.starts_with("vault") != is_vault);
                let others: Vec<_> = others.collect();
                for (name, content) in &others {
                    assert!(has(&after, content), "{context}: {name}");
                }
                if a == b {
                    // Not once more for every attempt.
                    let kept = after.files().into_keys();
                    let kept = kept.filter(|name| name.contains(".outside-"));
                    assert_eq!(kept.count(), others.len(), "{context}");
                }
            }
        }
    }
}
