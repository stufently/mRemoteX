use super::*;

/// One password is added, one replaced and one removed.
#[test]
fn every_stop_leaves_old_or_new() {
    let mut old = Document::default();
    let replaced = server(&mut old, "a.example");
    let removed = server(&mut old, "b.example");
    for id in [replaced, removed] {
        set_password(&mut old, id, Some("old"));
    }
    let mut new = old.clone();
    let added = server(&mut new, "c.example");
    set_password(&mut new, added, Some("added"));
    set_password(&mut new, replaced, Some("new"));
    set_password(&mut new, removed, None);

    let before = saved(&[&old]);
    let save = |mut store: Box<Store>| store.save(connections(&new)).is_ok();
    let (first, end) = operations(&before, store, |store| assert!(save(store)));
    // Two files with five operations each.
    assert_eq!(end - first, 10);
    let mut seen = [0, 0];
    for stop in first..=end {
        let disk = share(before.clone().stop_after(stop));
        assert_eq!(save(store(&disk)), stop == end, "stop {stop}");
        let (mut store, read, warnings) = restart(look(&disk));
        assert!(read == old || read == new, "stop {stop}");
        seen[usize::from(read == new)] += 1;
        // Every saved password is there.
        assert_eq!(warnings, [], "stop {stop}");
        store.save(connections(&new)).unwrap();
    }
    assert!(seen[0] > 5 && seen[1] > 1, "{seen:?}");
}

#[test]
fn host_and_password_change_together() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let save = |mut store: Box<Store>| {
        let _ = store.save(connections(&steps.documents[1]));
    };
    let (first, end) = operations(&before, store, save);
    let mut seen = Vec::new();
    for stop in first..=end {
        let disk = share(before.clone().stop_after(stop));
        save(store(&disk));
        let context = format!("stop {stop}");
        let (step, has_password) = steps.which(&restart(look(&disk)).1, &context);
        assert!(has_password, "{context}");
        seen.push(step);
    }
    assert!(seen.is_sorted() && seen.first() == Some(&0) && seen.last() == Some(&1));
}
