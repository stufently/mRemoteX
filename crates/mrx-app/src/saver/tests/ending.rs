//! The end of the program: how long it waits, and for what.

use mrx_core::Document;

use super::*;

#[test]
fn the_end_waits_for_what_was_sent() {
    let dir = tempfile::tempdir().unwrap();
    let (go_on, saver, end) = waiting(&dir);
    let first = saver.save(Part::KnownHosts(hosts(&["a"])));
    let second = saver.save(Part::KnownHosts(hosts(&["a", "b"])));
    let disk = thread::spawn(move || {
        sleep(SHORT);
        drop(go_on);
    });
    assert_eq!(end.finish(LONG), End::Done);
    assert_eq!(in_folder(dir.path()), hosts(&["a", "b"]));
    for answer in [first, second] {
        assert!(matches!(answer.blocking_recv(), Ok(Ok(_))));
    }
    // Nobody hangs who comes too late, and another program can use the folder.
    let late = saver.save(Part::KnownHosts(Vec::new()));
    assert!(late.blocking_recv().is_err());
    assert!(matches!(open(dir.path()), Ok(Opened::Ready(..))));
    disk.join().unwrap();
}

#[test]
fn a_dead_disk_does_not_hold_the_end_forever() {
    let dir = tempfile::tempdir().unwrap();
    let (_go_on, saver, end) = waiting(&dir);
    let start = Instant::now();
    assert_eq!(end.finish(LONG), End::Done, "there is nothing to wait for");
    assert!(start.elapsed() < LONG / 2);

    let (_go_on_too, saver_too, end) = waiting(&dir);
    let _answer = saver_too.save(Part::KnownHosts(hosts(&["a"])));
    assert_eq!(end.finish(SHORT), End::TooSlow);
    drop(saver);

    // The user has agreed to lose the changes.
    let (_go_on_again, saver, end) = waiting(&dir);
    let _answer = saver.save(Part::KnownHosts(hosts(&["a"])));
    saver.abandon();
    assert_eq!(end.finish(LONG), End::Done);
    assert!(start.elapsed() < LONG / 2);
}

/// The next program can open the folder only when this one has left it.
#[test]
fn a_restart_waits_until_the_folder_is_free() {
    let dir = tempfile::tempdir().unwrap();
    let (go_on, saver, end) = waiting(&dir);
    saver.restart();
    assert_eq!(end.finish(SHORT), End::TooSlow, "nothing was saved, but");
    drop(go_on);
    assert_eq!(end.finish(LONG), End::Restart);
    assert!(matches!(open(dir.path()), Ok(Opened::Ready(..))));
}

/// Windows ends the program: the window is gone before the last save has failed.
#[test]
fn a_last_save_that_fails_is_not_the_usual_end() {
    let new_disk = || FailingDisk::new::<String>([]);
    let tree = |saver: &Saver| {
        let Document { tree, secrets, .. } = Document::default();
        saver.save(Part::Connections { tree, secrets })
    };
    let started = || {
        let disk = Disk::new(Mutex::new(new_disk()));
        let of_store = disk.clone();
        let started = start(Path::new("not used"), move || {
            mrx_store::open_on(Box::new(of_store.clone()), Arc::new(NoProtector))
        });
        (disk, started.saver, started.end, started.first)
    };
    for (abandoned, works_again) in [(false, false), (true, false), (false, true)] {
        let (disk, saver, end, first) = started();
        assert!(first.blocking_recv().is_ok());
        *disk.lock().unwrap() = new_disk().stop_after(0);
        assert!(tree(&saver).blocking_recv().unwrap().is_err());
        *disk.lock().unwrap() = new_disk();
        // This is not about the document.
        let keys = saver.save(Part::KnownHosts(hosts(&["a"])));
        assert_eq!(keys.blocking_recv(), Ok(Ok(())));
        if abandoned {
            saver.abandon();
        }
        if works_again {
            assert_eq!(tree(&saver).blocking_recv(), Ok(Ok(())));
        }
        let ended = end.finish(LONG);
        match abandoned || works_again {
            true => assert_eq!(ended, End::Done),
            false => {
                let End::Failed(reason) = ended else {
                    panic!("{ended:?}");
                };
                let text = strings::closed_unsaved(&reason);
                assert!(
                    text.contains("connections.json cannot be written"),
                    "{text}"
                );
            }
        }
    }
}

/// Then nobody has saved what was sent.
#[test]
fn a_thread_that_dies_before_the_last_save_is_not_the_usual_end() {
    let dir = tempfile::tempdir().unwrap();
    let started = start(dir.path(), || panic!("a bug in a test"));
    let Document { tree, secrets, .. } = Document::default();
    let answer = started.saver.save(Part::Connections { tree, secrets });
    assert!(answer.blocking_recv().is_err());
    assert_ne!(started.end.finish(LONG), End::Done);
}

/// The place of a window is written while the program ends. It is not worth a long wait.
#[test]
fn settings_are_written_at_the_end_but_hold_up_nothing() {
    let settings = Settings {
        tree_width: 333,
        ..Settings::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let (go_on, saver, end) = waiting(&dir);
    let saved = saver.save_settings(settings.clone());
    let disk = thread::spawn(move || {
        sleep(SHORT);
        drop(go_on);
    });
    assert_eq!(end.finish(LONG), End::Done);
    assert!(matches!(saved.blocking_recv(), Ok(Ok(()))));
    assert_eq!(mrx_store::load_settings(dir.path()).0, settings);
    disk.join().unwrap();

    let dir = tempfile::tempdir().unwrap();
    let (_go_on, saver, end) = waiting(&dir);
    let _saved = saver.save_settings(settings.clone());
    let start = Instant::now();
    assert_eq!(end.finish(LONG), End::Done, "no error for the user");
    assert!(start.elapsed() < LONG / 2);
}

/// Another program has the lock.
#[test]
fn settings_of_another_program_stay() {
    let dir = tempfile::tempdir().unwrap();
    let _other = open(dir.path());
    let path = dir.path().to_owned();
    let started = start(dir.path(), move || open(&path));
    let saved = started.saver.save_settings(Settings::default());
    assert!(saved.blocking_recv().is_err());
    assert!(!dir.path().join("settings.json").exists());
}
