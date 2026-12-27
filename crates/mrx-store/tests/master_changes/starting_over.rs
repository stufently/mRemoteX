use super::*;
use mrx_store::{MAX_FILE, ShownFile};
use std::io::Write as _;

fn over(
    waiting: Box<LockedStore>,
    delete: &[ShownFile],
) -> Result<Opened, (Box<LockedStore>, MasterError)> {
    waiting.start_over(delete)
}

fn assert_left(error: &MasterError, expected: &[&str]) {
    assert!(
        matches!(error, MasterError::FilesLeft(names) if names == expected),
        "{error:?}"
    );
}

#[test]
fn start_over_keeps_the_locked_file() {
    let (dir, document) = vault_folder();
    let before = files(dir.path());
    let waiting = locked(start(dir.path()));
    assert!(waiting.open_files().unwrap().is_empty());
    let (mut store, read, warnings) = ready(over(waiting, &[]).ok().unwrap());
    assert!(read == Document::default());
    assert_eq!(warnings, []);
    assert!(!store.has_master_password());
    let kept = named(&files(dir.path()), "vault.mrx.locked-");
    assert_eq!(kept.len(), 2);
    assert!(before.values().all(|content| kept.contains(content)));
    assert!(read_vault(&before["vault.mrx"]).0 == document);
    // The new start can be saved, and turned into a vault again.
    let (new, _) = example();
    save_all(&mut store, &new);
    turn_on(&mut store, &[]).unwrap();
    drop(store);
    assert!(unlock(start(dir.path())).unwrap().1 == new);
}

#[test]
fn nothing_is_deleted_without_consent() {
    let (dir, ..) = returned();
    let mut waiting = locked(start(dir.path()));
    let before = files(dir.path());
    let shown = waiting.open_files().unwrap();
    let expected: Vec<_> = before
        .keys()
        .filter(|name| !name.starts_with("vault"))
        .collect();
    assert_eq!(names_of(&shown), expected);
    for agreed in [&[][..], &shown[1..]] {
        let left = names_of(&shown[..shown.len() - agreed.len()]);
        let error;
        (waiting, error) = over(waiting, agreed).err().unwrap();
        assert_left(&error, &left);
        assert!(files(dir.path()) == before);
    }
    let (_, read, _) = ready(over(waiting, &shown).ok().unwrap());
    assert!(read == Document::default());
    let after = files(dir.path());
    assert!(
        after
            .keys()
            .all(|name| name.starts_with("vault.mrx.locked-"))
    );
}

/// A person agreed to delete what was there, not what came later.
#[test]
fn consent_is_only_for_what_was_shown() {
    let (dir, ..) = returned();
    let waiting = locked(start(dir.path()));
    let shown = waiting.open_files().unwrap();
    fs::write(
        dir.path().join("connections.json"),
        r#"{"version": 1, "nodes": []}"#,
    )
    .unwrap();
    fs::write(dir.path().join("session.json.v1"), "older").unwrap();
    let before = files(dir.path());
    let (waiting, error) = over(waiting, &shown).err().unwrap();
    assert_left(&error, &["connections.json", "session.json.v1"]);
    assert!(files(dir.path()) == before);
    let shown = waiting.open_files().unwrap();
    assert!(over(waiting, &shown).is_ok());
}

/// Nothing of these fits into the memory of a small computer, but a person can agree to it.
#[test]
fn files_that_are_too_long_are_told_apart() {
    let (dir, _) = vault_folder();
    let path = dir.path().join("session.json.bak");
    let file = fs::File::create(&path).unwrap();
    file.set_len(MAX_FILE as u64 + 1).unwrap();
    let waiting = locked(start(dir.path()));
    let shown = waiting.open_files().unwrap();
    // As long as before.
    (&file).write_all(b"theirs").unwrap();
    let (waiting, error) = over(waiting, &shown).err().unwrap();
    assert_left(&error, &["session.json.bak"]);
    assert_eq!(file.metadata().unwrap().len(), MAX_FILE as u64 + 1);
    drop(file);
    let shown = waiting.open_files().unwrap();
    assert!(over(waiting, &shown).is_ok());
    assert!(!path.exists());
}

/// Somebody puts something else into its place, or it was never begun by this program.
#[test]
fn an_unfinished_file_goes_only_as_it_was_shown() {
    let (dir, _) = vault_folder();
    let (new, copy) = ("connections.json.new", "session.json.bak.new");
    let path = |name: &str| dir.path().join(name);
    let put = |name: &str, content: &str, length: u64| {
        fs::write(path(name), content).unwrap();
        let file = fs::File::options().write(true).open(path(name));
        file.unwrap().set_len(length).unwrap();
    };
    let (whole, too_long) = (r#"{"version": 1, "nodes": []}"#, MAX_FILE as u64 + 1);
    put(new, whole, whole.len() as u64);
    let mut waiting = locked(start(dir.path()));
    let mut shown = waiting.open_files().unwrap();
    assert_eq!(names_of(&shown), [new]);
    let mut error;
    for length in [5, too_long] {
        put(new, whole, length);
        (waiting, error) = over(waiting, &shown).err().unwrap();
        assert_left(&error, &[new]);
        assert_eq!(path(new).metadata().unwrap().len(), length);
    }

    // Next to the file itself, and one that is no data if it is short.
    put("connections.json", whole, whole.len() as u64);
    put(copy, "", too_long);
    shown = waiting.open_files().unwrap();
    assert_eq!(names_of(&shown), ["connections.json", new, copy]);
    (waiting, error) = over(waiting, &shown[..1]).err().unwrap();
    assert_left(&error, &[new, copy]);
    assert!(over(waiting, &shown).is_ok());
    assert!(!path(new).exists() && !path(copy).exists());
}

/// Only its name could be deleted: the content would stay readable somewhere else.
#[test]
fn a_link_stops_the_new_start() {
    for name in ["session.json", "connections.json.new"] {
        let (dir, ..) = returned();
        let outside = tempfile::tempdir_in(dir.path().parent().unwrap()).unwrap();
        let elsewhere = outside.path().join("elsewhere");
        let link = dir.path().join(name);
        fs::write(&elsewhere, "{").unwrap();
        let _ = fs::remove_file(&link);
        fs::hard_link(&elsewhere, &link).unwrap();
        let before = files(dir.path());
        let waiting = locked(start(dir.path()));
        let shown = waiting.open_files().unwrap();
        let (waiting, error) = over(waiting, &shown).err().unwrap();
        assert!(
            matches!(&error, MasterError::Store(StoreError::Io(file, _)) if name.starts_with(file.name())),
            "{error:?}"
        );
        assert!(files(dir.path()) == before, "{name}");
        fs::remove_file(link).unwrap();
        assert!(over(waiting, &shown).is_ok());
    }
}

/// Every version of the vault can be the one that is wanted when the password is back.
#[test]
fn a_damaged_vault_and_its_copies_are_kept() {
    let (dir, _) = vault_folder();
    let path = |name: &str| dir.path().join(name);
    fs::rename(path("vault.mrx"), path("vault.mrx.new")).unwrap();
    fs::write(path("vault.mrx"), "damaged").unwrap();
    let before = files(dir.path());
    let waiting = locked(start(dir.path()));
    assert!(waiting.damage().is_some());
    let (_, read, _) = ready(over(waiting, &[]).ok().unwrap());
    assert!(read == Document::default());
    let kept = named(&files(dir.path()), "vault.mrx.locked-");
    assert_eq!(kept.len(), 3);
    assert!(before.values().all(|content| kept.contains(content)));

    // Without any vault the open files still need consent.
    let (dir, ..) = returned();
    let waiting = locked(start(dir.path()));
    for name in ["vault.mrx", "vault.mrx.bak"] {
        fs::remove_file(dir.path().join(name)).unwrap();
    }
    let shown = waiting.open_files().unwrap();
    let (waiting, error) = over(waiting, &[]).err().unwrap();
    assert_left(&error, &names_of(&shown));
    assert!(ready(over(waiting, &shown).ok().unwrap()).1 == Document::default());
    assert!(files(dir.path()).is_empty());
}
