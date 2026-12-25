use super::*;

#[test]
fn power_loss_never_mixes() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let save = |mut store: Box<Store>| store.save(connections(&steps.documents[1])).is_ok();
    let (first, end) = operations(&before, store, |store| assert!(save(store)));
    for dir_sync_works in [true, false] {
        for stop in first..=end {
            for lost in losses(first, end) {
                let context = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let mut disk = before.clone().stop_after(stop).lose(lost);
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let disk = share(disk);
                let done = save(store(&disk));
                let read = restart(look(&disk).after_power_loss()).1;
                let (step, has_password) = steps.which(&read, &context);
                // The worst that can happen: the new password is asked for again.
                assert!(has_password || (step == 1 && !dir_sync_works), "{context}");
                if done && dir_sync_works {
                    assert_eq!(step, 1, "{context}");
                }
            }
        }
    }
}

/// Without `sync_dir` a power loss can also undo saves before the last one.
#[test]
fn several_saves_never_mix() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let save = |mut store: Box<Store>| {
        for document in &steps.documents[1..] {
            let _ = store.save(connections(document));
        }
    };
    let (first, end) = operations(&before, store, save);
    for dir_sync_works in [true, false] {
        for stop in first..=end {
            for lost in losses(first, end) {
                let context = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let mut disk = before.clone().stop_after(stop).lose(lost);
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let disk = share(disk);
                save(store(&disk));
                let read = restart(look(&disk).after_power_loss()).1;
                let (_, has_password) = steps.which(&read, &context);
                assert!(has_password || !dir_sync_works, "{context}");
            }
        }
    }
}
