use super::*;
use mrx_store::Problem;

const OPEN: [DataFile; 4] = [
    DataFile::Connections,
    DataFile::Session,
    DataFile::KnownHosts,
    DataFile::Secrets,
];

/// The part of the document that is in the file.
fn same(file: DataFile, a: &Document, b: &Document) -> bool {
    match file {
        DataFile::Connections => a.tree == b.tree,
        DataFile::Session => a.session == b.session,
        DataFile::KnownHosts => a.known_hosts == b.known_hosts,
        DataFile::Secrets | DataFile::Vault => a.secrets == b.secrets,
    }
}

fn others(files: &Files, file: DataFile) -> Files {
    let others = files
        .iter()
        .filter(|(name, _)| !name.starts_with(file.name()));
    others
        .map(|(name, content)| (name.clone(), content.clone()))
        .collect()
}

#[test]
fn the_previous_copy_is_used_after_a_question() {
    for file in OPEN {
        for damaged in [Some(b"{ damaged".as_slice()), None] {
            let (dir, _) = folder();
            let path = dir.path().join(file.name());
            match damaged {
                Some(content) => fs::write(&path, content).unwrap(),
                None => fs::remove_file(&path).unwrap(),
            }
            let before = files(dir.path());
            let copy = &before[&format!("{}.bak", file.name())];

            let recovery = recovery(mrx_store::open(dir.path(), home()).unwrap());
            let (mut store, document, _) = ready(recovery.use_previous_copy().unwrap());
            let after = files(dir.path());
            assert_eq!(&after[file.name()], copy, "{file:?}");
            let kept = named(&after, &format!("{}.damaged-", file.name()));
            let expected: Vec<_> = damaged.map(<[u8]>::to_vec).into_iter().collect();
            assert_eq!(kept, expected, "{file:?}");
            assert!(others(&after, file) == others(&before, file));

            // The store goes on from there.
            save_all(&mut store, &document);
            drop(store);
            assert!(open(dir.path()).1 == document);
        }
    }
}

#[test]
fn a_file_is_set_aside_with_its_copy() {
    for file in OPEN {
        for (damaged, copy) in [(true, true), (true, false), (false, true)] {
            let (dir, complete) = folder();
            let path = dir.path().join(file.name());
            let copy_path = dir.path().join(format!("{}.bak", file.name()));
            let mut expected = Vec::new();
            if damaged {
                fs::write(&path, "{ damaged").unwrap();
                expected.push(b"{ damaged".to_vec());
            } else {
                fs::remove_file(&path).unwrap();
            }
            if copy {
                expected.push(fs::read(&copy_path).unwrap());
            } else {
                fs::remove_file(&copy_path).unwrap();
            }
            let before = files(dir.path());

            let recovery = recovery(mrx_store::open(dir.path(), home()).unwrap());
            let (mut store, document, warnings) = ready(recovery.set_aside().unwrap());
            assert!(same(file, &document, &Document::default()), "{file:?}");
            let missing = matches!(warnings[..], [Warning::SecretMissing(..)]);
            assert_eq!(missing, file == DataFile::Secrets, "{warnings:?}");
            let after = files(dir.path());
            let mut kept = named(&after, &format!("{}.damaged-", file.name()));
            kept.sort();
            expected.sort();
            assert_eq!(kept, expected, "{file:?}");
            assert!(others(&after, file) == others(&before, file));

            save_all(&mut store, &complete);
            drop(store);
            assert!(open(dir.path()).1 == complete);
        }
    }
}

#[test]
fn every_problem_is_a_question_of_its_own() {
    let (dir, _) = folder();
    fs::write(dir.path().join("connections.json"), "{").unwrap();
    fs::remove_file(dir.path().join("known_hosts.json")).unwrap();
    let first = recovery(mrx_store::open(dir.path(), home()).unwrap());
    let file = DataFile::Connections;
    let previous_copy = true;
    assert_eq!(
        first.problem(),
        &Problem::Damaged {
            file,
            previous_copy
        }
    );
    let second = recovery(first.set_aside().unwrap());
    let file = DataFile::KnownHosts;
    assert_eq!(second.problem(), &Problem::Missing { file });
    let (_, document, _) = ready(second.use_previous_copy().unwrap());
    assert_eq!(document.known_hosts, [host_key("a.example")]);
    assert!(document.tree.children(None).is_empty());
}

#[test]
fn without_a_copy_there_is_nothing_to_use() {
    let (dir, _) = folder();
    fs::write(dir.path().join("session.json"), "{").unwrap();
    fs::remove_file(dir.path().join("session.json.bak")).unwrap();
    // None, or one that is damaged too.
    for _ in 0..2 {
        let before = files(dir.path());
        let recovery = recovery(mrx_store::open(dir.path(), home()).unwrap());
        let error = recovery.use_previous_copy().err().unwrap();
        assert!(
            matches!(error, OpenError::Io(DataFile::Session, _)),
            "{error:?}"
        );
        assert_eq!(files(dir.path()), before);
        fs::write(dir.path().join("session.json.bak"), "{").unwrap();
    }
}

/// "Start without it" means without the save that was interrupted, too.
#[test]
fn an_unfinished_save_does_not_come_back() {
    let (dir, _) = folder();
    let path = |name: &str| dir.path().join(name);
    fs::copy(path("connections.json"), path("connections.json.new")).unwrap();
    fs::write(path("connections.json"), "{").unwrap();
    let recovery = recovery(mrx_store::open(dir.path(), home()).unwrap());
    let (_, document, _) = ready(recovery.set_aside().unwrap());
    assert!(document.tree.children(None).is_empty());
    assert!(!path("connections.json.new").exists());
}
