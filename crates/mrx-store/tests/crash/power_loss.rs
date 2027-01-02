use super::losses::everywhere;
use super::*;

/// Also of several saves: without `sync_dir` a power loss can undo those before the last one, too.
#[test]
fn power_loss_never_mixes() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    for last in [1, 2] {
        let save = |mut store: Box<Store>| {
            for document in &steps.documents[1..=last] {
                store.save(connections(document)).unwrap();
            }
        };
        everywhere(&before, store, save, |disk, case| {
            let context = &case.text;
            let (step, has_password) = steps.which(&restart(disk).1, context);
            // The worst that can happen: the new password is asked for again.
            assert!(
                has_password || ((step == 1 || last == 2) && !case.dir_sync_works),
                "{context}"
            );
            if case.finished && case.dir_sync_works {
                assert_eq!(step, last, "{context}");
            }
        });
    }
}
