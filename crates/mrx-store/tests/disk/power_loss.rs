use super::*;

#[test]
fn lost_erase_leaves_no_data() {
    let mut disk = FailingDisk::new([("vault.mrx", sealed())]).lose([0]);
    disk.erase("vault.mrx").unwrap();
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("vault.mrx", b"")]));
    assert_eq!(after.read("vault.mrx").unwrap(), None);

    // The same on a real disk.
    let (dir, disk) = real_disk();
    after.copy_to(dir.path()).unwrap();
    assert_eq!(files(dir.path()), after.files());
    assert_eq!(disk.read("vault.mrx").unwrap(), None);
}

#[test]
fn whole_new_file_is_finished() {
    let vault = sealed();
    let mut newer = b"MRXSTORE\x02\0\0\0".to_vec();
    newer.extend(b"only a newer version can check this");
    for (file, content) in [
        (TREE, NEW),
        (TREE, br#"{"version": 2, "future": true}"#),
        (DataFile::Vault, &vault),
        (DataFile::Vault, &newer),
    ] {
        let new = format!("{}.new", file.name());
        // An erased file whose deletion was lost is the same as no file.
        for old in [None, Some((file.name().to_owned(), Vec::new()))] {
            let (dir, mut disk) = real_disk();
            let written = [(new.clone(), content.to_vec())];
            let files_before = FailingDisk::new(written.into_iter().chain(old));
            files_before.copy_to(dir.path()).unwrap();
            assert_eq!(finish(&mut disk, file).unwrap(), Leftovers::default());
            assert_eq!(files(dir.path()), expected(&[(file.name(), content)]));
        }
    }
}

#[test]
fn cut_new_file_is_ignored() {
    let vault = sealed();
    for (file, content) in [(TREE, NEW), (DataFile::Vault, &vault)] {
        let new = format!("{}.new", file.name());
        for len in 0..content.len() {
            let mut disk = FailingDisk::new([(new.clone(), content[..len].to_vec())]);
            assert_eq!(finish(&mut disk, file).unwrap(), Leftovers::default());
            assert!(disk.files().is_empty(), "{len} bytes");
        }
    }
}

#[test]
fn an_existing_file_wins_over_a_new_one() {
    let damaged = b"damaged";
    let mut disk = FailingDisk::new([
        ("connections.json", damaged.to_vec()),
        ("connections.json.new", NEW.to_vec()),
        ("connections.json.bak", OLD.to_vec()),
        ("connections.json.bak.new", OLD.to_vec()),
        ("session.json.new", NEW.to_vec()),
    ]);
    finish(&mut disk, TREE).unwrap();
    let left = expected(&[
        ("connections.json", damaged),
        ("connections.json.bak", OLD),
        ("session.json.new", NEW),
    ]);
    assert_eq!(disk.files(), left);
}

/// Every stop, with every combination of lost renames, with and without `sync_dir`.
#[test]
fn a_power_loss_leaves_the_old_or_the_new_file() {
    let before = FailingDisk::new([
        ("connections.json", OLD.to_vec()),
        ("connections.json.bak", OLDER.to_vec()),
    ]);
    let mut full = before.clone();
    replace(&mut full, TREE, NEW).unwrap();
    let operations = full.operations();
    assert_eq!(operations, 5);

    for stop in 0..=operations {
        for lost in 0..1_usize << operations {
            for dir_sync_works in [true, false] {
                let lost: Vec<_> = (0..operations).filter(|n| lost >> n & 1 == 1).collect();
                let context = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let mut disk = before.clone().stop_after(stop).lose(lost.clone());
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let result = replace(&mut disk, TREE, NEW);
                assert_eq!(result.is_ok(), stop == operations, "{context}");

                let mut after = disk.after_power_loss();
                finish(&mut after, TREE).unwrap();
                let files = after.files();
                let tree = files["connections.json"].as_slice();
                let copy = files["connections.json.bak"].as_slice();
                assert_eq!(files.len(), 2, "{context}");
                assert!(
                    [(OLD, OLDER), (OLD, OLD), (NEW, OLD), (NEW, OLDER)].contains(&(tree, copy)),
                    "{context}"
                );
                if result.is_ok() && (dir_sync_works || lost.is_empty()) {
                    assert_eq!((tree, copy), (NEW, OLD), "{context}");
                }
            }
        }
    }
}

#[test]
fn the_first_file_is_there_or_not() {
    for stop in 0..=3 {
        for lost in [vec![], vec![1]] {
            let mut disk = FailingDisk::new::<String>([]).stop_after(stop).lose(lost);
            let _ = replace(&mut disk, TREE, NEW);
            let mut after = disk.after_power_loss();
            finish(&mut after, TREE).unwrap();
            let left: &[(&str, &[u8])] = if stop == 0 {
                &[]
            } else {
                &[("connections.json", NEW)]
            };
            assert_eq!(after.files(), expected(left), "stop {stop}");
        }
    }
}

/// The rules of the disk for tests: the tests of the store rely on them.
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
