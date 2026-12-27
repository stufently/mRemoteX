use super::*;
use mrx_store::{Kdf, KeySlot, read_header};

#[test]
fn turning_on_leaves_no_open_copies() {
    let (dir, mut document) = folder();
    let path = |name: &str| dir.path().join(name);
    fs::write(path("settings.json"), "{}").unwrap();
    // An older format, and a tree that was damaged once.
    fs::write(path("connections.json.v1"), "secret-name").unwrap();
    fs::write(path("connections.json"), "{ secret-name").unwrap();
    let question = recovery(start(dir.path()));
    let (mut store, copy, _) = ready(question.use_previous_copy().unwrap());
    let tree = connections(&document);
    assert!(copy.tree != document.tree);
    store.save(tree).unwrap();
    // A change by somebody else.
    fs::write(path("session.json"), r#"{"secret-tab.example": 1}"#).unwrap();
    store.keep_mine(DataFile::Session).unwrap();
    // Saved now, and read from the memory of this store.
    document.known_hosts.push(host_key("b.example"));
    document.session.active = Some(0);
    save_all(&mut store, &document);
    // An interrupted write.
    fs::write(path("connections.json.new"), "{ secret-name").unwrap();
    fs::write(path("known_hosts.json.bak.new"), "{ secret-key.example").unwrap();

    let extra = store.extra_files().unwrap();
    assert_eq!(extra.readable.len(), 2, "{extra:?}");
    assert!(
        extra.readable[0]
            .name()
            .starts_with("connections.json.damaged-")
    );
    assert!(
        extra.readable[1]
            .name()
            .starts_with("session.json.outside-")
    );
    let before = files(dir.path());
    for agreed in [&[][..], &extra.readable[1..]] {
        let error = turn_on(&mut store, agreed).unwrap_err();
        let expected = names_of(&extra.readable[..extra.readable.len() - agreed.len()]);
        assert!(
            matches!(&error, MasterError::FilesLeft(names) if *names == expected),
            "{error:?}"
        );
        assert!(files(dir.path()) == before);
        assert!(!store.has_master_password());
    }

    assert_eq!(turn_on(&mut store, &extra.readable).unwrap(), []);
    assert!(store.has_master_password());
    let after = files(dir.path());
    assert_eq!(names(dir.path()), ["settings.json", "vault.mrx"]);
    assert_nothing_readable(&after);
    drop(store);
    let (_, read, warnings) = unlock(start(dir.path())).unwrap();
    assert!(read == document);
    assert_eq!(warnings, []);
}

/// It opens only with another Windows account, so the vault cannot have what is in it.
#[test]
fn unreadable_base_survives_turning_on() {
    let (dir, _) = folder();
    let work = || std::sync::Arc::new(FakeProtector("work"));
    let (mut store, document, _) = ready(mrx_store::open(dir.path(), work()).unwrap());
    store.start_new_secrets().unwrap();
    let kept = named(&files(dir.path()), "secrets.mrx.unreadable-");
    assert_eq!(kept.len(), 2);
    let extra = store.extra_files().unwrap();
    assert_eq!(extra.encrypted.len(), 2);
    assert!(extra.readable.is_empty() && extra.older_password.is_empty());
    let id = document.tree.children(None)[0];
    let missing = Warning::SecretMissing(id, mrx_core::SecretKind::Password);
    assert_eq!(turn_on(&mut store, &[]).unwrap(), []);
    assert_eq!(named(&files(dir.path()), "secrets.mrx.unreadable-"), kept);
    assert_eq!(names(dir.path()).len(), 3);
    drop(store);
    let (_, read, warnings) = unlock(mrx_store::open(dir.path(), work()).unwrap()).unwrap();
    assert!(read == document);
    assert_eq!(warnings, [missing]);
}

#[test]
fn extra_files_are_only_those_of_the_program() {
    let (dir, _) = folder();
    let (store, ..) = open(dir.path());
    assert_eq!(
        store.extra_files().unwrap(),
        mrx_store::ExtraFiles::default()
    );
    let expected = [
        ("connections.json.damaged-1", 0),
        ("known_hosts.json.outside-1", 0),
        ("session.json.outside-1", 0),
        ("secrets.mrx.damaged-1", 1),
        ("secrets.mrx.outside-1", 1),
        ("secrets.mrx.unreadable-1", 1),
        ("vault.mrx.damaged-1", 2),
        ("vault.mrx.locked-1", 2),
        ("vault.mrx.outside-1", 2),
        ("vault.mrx.v1", 2),
    ];
    let others = ["connections.json.mine", "settings.json.damaged-1", "notes"];
    for name in expected.map(|(name, _)| name).iter().chain(&others) {
        fs::write(dir.path().join(name), "x").unwrap();
    }
    // Erased, only its name is still there.
    fs::write(dir.path().join("connections.json.damaged-2"), "").unwrap();
    let extra = store.extra_files().unwrap();
    let list = |kind| {
        let names = expected.iter().filter(|(_, of)| *of == kind);
        names.map(|(name, _)| *name).collect::<Vec<_>>()
    };
    assert_eq!(names_of(&extra.readable), list(0));
    assert_eq!(extra.encrypted, list(1));
    assert_eq!(names_of(&extra.older_password), list(2));
    // What is in a file is nobody's business.
    assert_eq!(format!("{:?}", extra.readable), format!("{:?}", list(0)));
}

#[test]
fn a_new_vault_has_the_default_numbers() {
    let (dir, _) = folder();
    let (mut store, ..) = open(dir.path());
    store.set_master_password(&MASTER.into(), &[]).unwrap();
    let file = &files(dir.path())["vault.mrx"];
    let slot = read_header(file).unwrap().slot().clone();
    assert!(matches!(slot, KeySlot::Argon2id { kdf, .. } if kdf == Kdf::DEFAULT));
}

/// Passwords of the tree before the last one are in `secrets.mrx`, but not in the vault.
#[test]
fn unused_passwords_do_not_get_into_the_vault() {
    let (dir, document) = vault_folder();
    let (read, sums) = read_vault(&files(dir.path())["vault.mrx"]);
    assert!(read == document);
    assert_eq!(sums.len(), 8);
}

/// A name of a file that is also elsewhere: only the name goes, and this is said.
#[test]
fn links_are_named_and_their_content_stays() {
    let (dir, document) = folder();
    let outside = tempfile::tempdir_in(dir.path().parent().unwrap()).unwrap();
    let elsewhere = outside.path().join("elsewhere");
    fs::hard_link(dir.path().join("known_hosts.json"), &elsewhere).unwrap();
    let theirs = outside.path().join("theirs");
    fs::write(&theirs, "theirs").unwrap();
    let extra = "connections.json.outside-1".to_owned();
    fs::hard_link(&theirs, dir.path().join(&extra)).unwrap();
    let content = fs::read(&elsewhere).unwrap();
    let (mut store, ..) = open(dir.path());
    let agreed = shown(&store, &[&extra]);
    let warnings = turn_on(&mut store, &agreed).unwrap();
    let known_hosts = "known_hosts.json".to_owned();
    let expected = [extra, known_hosts].map(Warning::LinkRemoved);
    assert_eq!(warnings, expected);
    assert_eq!(names(dir.path()), ["vault.mrx"]);
    assert_eq!(fs::read(&elsewhere).unwrap(), content);
    assert_eq!(fs::read(&theirs).unwrap(), b"theirs");
    drop(store);
    assert!(unlock(start(dir.path())).unwrap().1 == document);
}
