use super::*;
use mrx_store::{Opened, Problem};

type Content<'a> = Option<&'a [u8]>;

const ALL: [DataFile; 5] = [
    DataFile::Connections,
    DataFile::Session,
    DataFile::KnownHosts,
    DataFile::Secrets,
    DataFile::Vault,
];

fn newer(file: DataFile) -> &'static [u8] {
    match file {
        DataFile::Session => br#"{"version": 4, "future": []}"#,
        DataFile::Connections => br#"{"version": 3, "future": []}"#,
        DataFile::Secrets | DataFile::Vault => b"MRXSTORE\x02\0\0\0 only a newer version knows",
        DataFile::KnownHosts => br#"{"version": 2, "future": []}"#,
    }
}

fn newer_version(file: DataFile) -> u32 {
    match file {
        DataFile::Session => 4,
        DataFile::Connections => 3,
        _ => 2,
    }
}

/// A good file, but not what belongs there.
fn of_another_kind(file: DataFile) -> Vec<u8> {
    match file {
        DataFile::Secrets => vault(),
        DataFile::Vault => fs::read(folder().0.path().join("secrets.mrx")).unwrap(),
        _ => br#"{"version": 1, "color": "red"}"#.to_vec(),
    }
}

/// Every state, with something unfinished next to it: it must also stay.
#[test]
fn damaged_newer_and_missing_files_are_never_overwritten() {
    for file in ALL {
        let whole = |previous_copy| Problem::Damaged {
            file,
            previous_copy,
        };
        let missing = Problem::Missing { file };
        let foreign = of_another_kind(file);
        let long = vec![b' '; mrx_store::MAX_FILE + 1];
        let bad = Some(b"{".as_slice());
        // The file, its copy (a good one if there is nothing here) and the problem. No
        // problem: the file or the copy is newer.
        let states: [(Content<'_>, Option<Content<'_>>, Option<Problem>); 9] = [
            (bad, None, Some(whole(true))),
            (bad, Some(None), Some(whole(false))),
            (bad, Some(bad), Some(whole(false))),
            (Some(&foreign), None, Some(whole(true))),
            (Some(&long), None, Some(whole(true))),
            (Some(newer(file)), None, None),
            (None, None, Some(missing)),
            (None, Some(bad), Some(whole(false))),
            (None, Some(Some(newer(file))), None),
        ];
        for (index, (main, copy, expected)) in states.into_iter().enumerate() {
            let (dir, _) = folder();
            let path = dir.path().join(file.name());
            let copy_path = dir.path().join(format!("{}.bak", file.name()));
            if file == DataFile::Vault {
                fs::write(&copy_path, vault()).unwrap();
            }
            match main {
                Some(content) => fs::write(&path, content).unwrap(),
                None => drop(fs::remove_file(&path)),
            }
            match copy {
                Some(Some(content)) => fs::write(&copy_path, content).unwrap(),
                Some(None) => fs::remove_file(&copy_path).unwrap(),
                None => {}
            }
            let own = format!("{}.new", file.name());
            for unfinished in [&own, "connections.json.new", "session.json.bak.new"] {
                fs::write(dir.path().join(unfinished), "{").unwrap();
            }
            let before = files(dir.path());

            let context = format!("{file:?}, state {index}");
            match (mrx_store::open(dir.path(), home()), expected) {
                (
                    Err(OpenError::Newer {
                        file: named,
                        version,
                    }),
                    None,
                ) => {
                    assert_eq!((named, version), (file, newer_version(file)), "{context}");
                }
                (Ok(Opened::Locked(_)), Some(_)) if file == DataFile::Vault => {}
                (Ok(opened), Some(expected)) => assert_eq!(problem(opened), expected, "{context}"),
                (Err(error), _) => panic!("{context}: {error}"),
                (Ok(_), None) => panic!("{context}: a newer file was opened"),
            }
            assert!(files(dir.path()) == before, "{context}");
        }
    }
}

/// "Newer" allows only to close the program, so it comes before every question.
#[test]
fn a_newer_file_comes_before_a_damaged_one() {
    let (dir, _) = folder();
    fs::write(dir.path().join("connections.json"), "{").unwrap();
    fs::write(dir.path().join("session.json"), newer(DataFile::Session)).unwrap();
    let error = mrx_store::open(dir.path(), home()).err().unwrap();
    let file = DataFile::Session;
    assert!(matches!(error, OpenError::Newer { file: named, version: 4 } if named == file));
}

/// Whatever sign of a vault there is, the open files are not read. Here they are damaged,
/// and nobody notices.
#[test]
fn next_to_a_vault_open_files_are_not_read() {
    for name in ["vault.mrx", "vault.mrx.new", "vault.mrx.bak"] {
        let (dir, _) = folder();
        fs::write(dir.path().join("connections.json"), "{").unwrap();
        fs::write(dir.path().join("session.json.new"), "{").unwrap();
        let mut expected = files(dir.path());
        let content = vault();
        fs::write(dir.path().join(name), &content).unwrap();
        let opened = mrx_store::open(dir.path(), home()).unwrap();
        assert!(matches!(opened, Opened::Locked(_)), "{name}");
        // An interrupted rename is finished.
        let name = name.trim_end_matches(".new");
        expected.insert(name.to_owned(), content);
        assert!(files(dir.path()) == expected, "{name}");

        let error = mrx_store::open(dir.path(), home()).err().unwrap();
        assert!(matches!(error, OpenError::InUse { .. }), "{error:?}");
        drop(opened);
        assert!(mrx_store::open(dir.path(), home()).is_ok());
    }
}

/// The mark of an erased vault whose deletion was lost.
#[test]
fn an_empty_vault_is_none() {
    let (dir, document) = folder();
    fs::write(dir.path().join("vault.mrx"), "").unwrap();
    fs::write(dir.path().join("vault.mrx.bak"), "").unwrap();
    assert!(open(dir.path()).1 == document);
}
