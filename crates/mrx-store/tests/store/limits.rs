use super::*;
use mrx_core::{Command, Secrets};
use mrx_store::MAX_FILE;

#[test]
fn too_large_file_is_never_written() {
    let (dir, saved) = folder();
    let id = saved.tree.children(None)[0];
    let (mut store, ..) = open(dir.path());
    let before = files(dir.path());

    // The tree. A new password must not be written either.
    let mut large = saved.clone();
    set_password(&mut large, id, Some("three"));
    let mut props = large.tree.get(id).unwrap().own.clone();
    props.login_command = Some("x".repeat(MAX_FILE));
    run(&mut large, Command::SetProps { id, props });
    let error = store.save(connections(&large)).unwrap_err();
    assert!(
        matches!(error, StoreError::TooLarge(DataFile::Connections)),
        "{error:?}"
    );
    assert!(files(dir.path()) == before);

    // The passwords: base64 makes them longer by a third.
    let mut changed = saved.clone();
    set_password(&mut changed, id, Some("three"));
    let secret = password_id(&changed, id).unwrap();
    let secrets: Secrets = [(secret, "x".repeat(MAX_FILE / 4 * 3).into())]
        .into_iter()
        .collect();
    let tree = changed.tree.clone();
    let error = store.save(Part::Connections { tree, secrets }).unwrap_err();
    assert!(
        matches!(error, StoreError::TooLarge(DataFile::Secrets)),
        "{error:?}"
    );
    assert!(files(dir.path()) == before);

    let hosts = vec![host_key(&"x".repeat(MAX_FILE / 2))];
    let error = store.save(Part::KnownHosts(hosts)).unwrap_err();
    assert!(
        matches!(error, StoreError::TooLarge(DataFile::KnownHosts)),
        "{error:?}"
    );
    assert!(files(dir.path()) == before);

    // Nothing of this was remembered.
    store.save(connections(&changed)).unwrap();
    drop(store);
    assert!(open(dir.path()).1 == changed);
}
