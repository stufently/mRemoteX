//! A new start without the password must never show what was there.

use super::losses::{everywhere, next, on_home, two_documents, unlocked, vault_of, with_content};
use super::*;
use std::collections::BTreeMap;

fn over(opened: Opened) -> Result<Opened, mrx_store::MasterError> {
    let waiting = locked(opened);
    let shown = waiting.open_files().unwrap_or_default();
    waiting.start_over(&shown).map_err(|(_, error)| error)
}

/// Every folder with a vault that turning on or off can leave, one of each kind.
fn interrupted() -> Vec<FailingDisk> {
    let (old, document) = two_documents();
    let found = Mutex::new(BTreeMap::new());
    let keep = |disk: FailingDisk, _: &losses::Case| {
        if matches!(next(&disk).1, Opened::Locked(_)) {
            found
                .lock()
                .unwrap()
                .entry(with_content(&disk))
                .or_insert(disk);
        }
    };
    let on = |opened| {
        let _ = turn_on(&mut ready(opened).0, &[]);
    };
    everywhere(&saved(&[&old, &document]), on_home, on, keep);
    let off = |mut store: Box<Store>| {
        let _ = store.remove_master_password(&MASTER.into());
    };
    everywhere(&vault_of(&[&old, &document]), unlocked, off, keep);
    let found: Vec<_> = found.into_inner().unwrap().into_values().collect();
    assert!(found.len() > 15, "{}", found.len());
    found
}

/// The vault stays, wherever it is, and nothing can be read without the password.
fn check(disk: &FailingDisk, vault: &[u8], context: &str) -> bool {
    assert!(has(disk, vault), "{context}");
    match next(disk).1 {
        Opened::Locked(_) => false,
        Opened::Ready(_, read, _) => {
            assert!(read == Document::default(), "{context}");
            let left = with_content(disk);
            let is_vault = |name: &String| name.starts_with("vault.mrx.locked-");
            assert!(left.iter().all(is_vault), "{context}: {left:?}");
            true
        }
        Opened::Problem(question) => panic!("{context}: {:?}", question.problem()),
    }
}

/// What the start takes for the vault.
fn vault_in(disk: &FailingDisk) -> Vec<u8> {
    let files = disk.files();
    let names = ["vault.mrx", "vault.mrx.new"].into_iter();
    let mut found = names.filter_map(|name| files.get(name));
    found.find(|content| !content.is_empty()).unwrap().clone()
}

#[test]
fn start_over_never_opens_leftovers() {
    for (kind, before) in interrupted().into_iter().enumerate() {
        let vault = vault_in(&before);
        let act = |opened| {
            let _ = over(opened);
        };
        everywhere(&before, on_home, act, |disk, case| {
            let context = format!("{kind}: {}", case.text);
            let is_new = check(&disk, &vault, &context);
            assert!(is_new || !(case.finished && case.nothing_lost), "{context}");
        });
    }
}

/// If a file cannot be erased, the vault stays where it is.
#[test]
fn errors_leave_the_vault_in_place() {
    for (kind, before) in interrupted().into_iter().enumerate() {
        // Cut while it was written: no data, but still readable.
        let mut files = before.files();
        files.insert("session.json.new".to_owned(), b"{ a.example".to_vec());
        let before = FailingDisk::new(files);
        let vault = vault_in(&before);
        let (first, end) = operations(&before, start, |opened| {
            over(opened).map(drop).unwrap();
        });
        for a in first..end {
            for b in a..=end {
                let context = format!("{kind}: failed {a} and {b}");
                let disk = share(before.clone().fail([a, b]));
                let result = over(start(&disk));
                let after = look(&disk);
                let open = |name: &String| !name.starts_with("vault");
                if with_content(&after).iter().any(open) {
                    assert!(result.is_err(), "{context}");
                    assert!(vault_in(&after) == vault, "{context}");
                }
                assert_eq!(check(&after, &vault, &context), result.is_ok(), "{context}");
                if result.is_err() {
                    // The other error can meet the second try.
                    let done = (0..2).any(|_| over(start(&disk)).is_ok());
                    assert!(done, "{context}");
                }
            }
        }
    }
}
