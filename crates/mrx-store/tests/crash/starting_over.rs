//! A new start without the password must never show what was there.

use super::losses::{everywhere, next, two_documents, unlocked, vault_of, with_content};
use super::meddler::{brings, meddled};
use super::unreadable::without;
use super::*;
use mrx_store::{MasterError, ShownFile};
use std::collections::BTreeMap;
use std::sync::OnceLock;

fn over(opened: Opened) -> Result<Opened, MasterError> {
    let waiting = locked(opened);
    let shown = waiting.open_files().unwrap_or_default();
    waiting.start_over(&shown).map_err(|(_, error)| error)
}

/// Every folder with a vault that turning on or off can leave, one of each kind.
fn interrupted() -> Vec<FailingDisk> {
    static FOUND: OnceLock<Vec<FailingDisk>> = OnceLock::new();
    FOUND.get_or_init(find_interrupted).clone()
}

fn find_interrupted() -> Vec<FailingDisk> {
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
    everywhere(&saved(&[&old, &document]), start, on, keep);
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
        everywhere(&before, start, act, |disk, case| {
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

/// It was cut when the program looked at it, so nobody was asked.
#[test]
fn an_unfinished_file_that_grows_meanwhile_stays() {
    let (old, document) = two_documents();
    let mut files = vault_of(&[&old, &document]).files();
    let (first, second) = ("connections.json.new", "session.json.new");
    for name in [first, second] {
        files.insert(name.to_owned(), b"{ cut".to_vec());
    }
    let theirs = b"{ cut, and more".to_vec();
    let meddle = brings(second, theirs.clone());
    let (disk, opened) = meddled(
        &FailingDisk::new(files.clone()),
        &format!("erase {first}"),
        meddle,
    );
    let error = over(opened).err().unwrap();
    assert!(
        matches!(&error, MasterError::FilesLeft(names) if *names == [second]),
        "{error:?}"
    );
    files.remove(first);
    files.insert(second.to_owned(), theirs);
    assert!(look(&disk).files() == files);
}

/// It can be the only place of the last save: nobody knows what is in the file itself.
#[test]
fn a_whole_unfinished_file_next_to_an_unreadable_one_is_data() {
    let (old, document) = two_documents();
    let (main, new) = ("connections.json", "connections.json.new");
    let mut files = vault_of(&[&old]).files();
    let tree = saved(&[&document]).files()[main].clone();
    files.insert(new.to_owned(), tree.clone());
    let shown = |files: &BTreeMap<String, Vec<u8>>| {
        let disk = share(FailingDisk::new(files.clone()));
        let waiting = locked(open_on(without(&disk, main), home()).unwrap());
        let shown = waiting.open_files().unwrap();
        let shown: Vec<_> = names_of(&shown).into_iter().map(str::to_owned).collect();
        let error = waiting.start_over(&[]).err().map(|(_, error)| error);
        assert!(look(&disk).files().get(new) == files.get(new));
        assert!(matches!(&error, Some(MasterError::FilesLeft(names)) if *names == shown));
        shown
    };
    // It is not in the list of the folder, but reading it is refused.
    assert_eq!(shown(&files), [new]);
    files.insert(main.to_owned(), tree);
    assert_eq!(shown(&files), [main, new]);
    // Cut, so there is no data in it, whatever the other one is.
    files.insert(new.to_owned(), b"{ cut".to_vec());
    assert_eq!(shown(&files), [main]);
}

/// The question shows it, but nobody knows what an agreement would be about.
#[test]
fn a_file_that_cannot_be_read_stops_the_new_start() {
    let (old, document) = two_documents();
    let mut files = vault_of(&[&old]).files();
    files.extend(saved(&[&old, &document]).files());
    let unfinished = ["connections.json.new", "session.json.bak.new"];
    for name in unfinished {
        files.insert(name.to_owned(), b"{ cut".to_vec());
    }
    for name in ["connections.json", unfinished[0], unfinished[1]] {
        let disk = share(FailingDisk::new(files.clone()));
        let waiting = locked(open_on(without(&disk, name), home()).unwrap());
        let mut shown = waiting.open_files().unwrap();
        let error = waiting.start_over(&shown).err().unwrap().1;
        assert!(
            matches!(&error, MasterError::FilesLeft(names) if *names == [name]),
            "{error:?}"
        );
        assert!(look(&disk).files() == files, "{name}");
        shown.retain(|file| !ShownFile::is_readable(file));
        assert_eq!(names_of(&shown), [name]);
        assert!(over(start(&disk)).is_ok(), "{name}");
    }
}
