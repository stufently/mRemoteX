mod common;

use common::{folder, run, save_password, secret, server, set_props, use_key};
use mrx_core::{AuthKind, Document, NodeId, Secret, SecretKind, SecretSource, Secrets, Source};

fn prod_eu_web() -> (Document, NodeId, NodeId, NodeId) {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let eu = folder(&mut doc, Some(prod), "EU");
    let web = server(&mut doc, Some(eu), "web");
    (doc, prod, eu, web)
}

#[test]
fn nearest_folder_wins_and_is_named() {
    let (mut doc, prod, eu, web) = prod_eu_web();
    set_props(&mut doc, prod, |own| {
        own.user = Some("admin".into());
        own.port = Some(2222);
    });
    set_props(&mut doc, eu, |own| own.port = Some(2200));

    let r = doc.tree.resolve(web).unwrap();
    assert_eq!((r.port.value, r.port.from), (2200, Source::Folder(eu)));
    assert_eq!(
        (r.user.value.as_deref(), r.user.from),
        (Some("admin"), Source::Folder(prod))
    );
    assert_eq!(
        (r.keepalive_secs.value, r.keepalive_secs.from),
        (30, Source::Default)
    );
    // The properties of a folder are shown too.
    let r = doc.tree.resolve(eu).unwrap();
    assert_eq!((r.port.value, r.port.from), (2200, Source::Own));
}

#[test]
fn defaults() {
    let (doc, _, _, web) = prod_eu_web();
    let r = doc.tree.resolve(web).unwrap();
    assert_eq!((r.port.value, r.port.from), (22, Source::Default));
    assert_eq!((r.user.value, r.user.from), (None, Source::Default));
    assert_eq!(
        (r.auth.value, r.auth.from),
        (AuthKind::Password, Source::Default)
    );
    assert!(r.key_files.value.is_empty());
    assert_eq!(
        (r.password.value, r.password.from),
        (Secret::Ask, Source::Default)
    );
    assert_eq!(
        (r.passphrase.value, r.passphrase.from),
        (Secret::Ask, Source::Default)
    );
    assert_eq!(r.login_command.value, None);
}

#[test]
fn every_setting_is_inherited() {
    let (mut doc, prod, _, web) = prod_eu_web();
    use_key(&mut doc, prod, "prod.key");
    set_props(&mut doc, prod, |own| {
        own.login_command = Some("tmux".into());
        own.keepalive_secs = Some(0);
    });
    let password = save_password(&mut doc, prod, "one");

    let from = Source::Folder(prod);
    let r = doc.tree.resolve(web).unwrap();
    assert_eq!((r.auth.value, r.auth.from), (AuthKind::KeyFile, from));
    assert_eq!(r.key_files.value, [std::path::PathBuf::from("prod.key")]);
    assert_eq!(r.key_files.from, from);
    assert_eq!(
        (r.password.value, r.password.from),
        (Secret::Saved(password), from)
    );
    assert_eq!(
        (r.login_command.value.as_deref(), r.login_command.from),
        (Some("tmux"), from)
    );
    assert_eq!((r.keepalive_secs.value, r.keepalive_secs.from), (0, from));
}

#[test]
fn an_own_empty_text_stops_the_folder() {
    let (mut doc, prod, _, web) = prod_eu_web();
    set_props(&mut doc, prod, |own| {
        own.user = Some("admin".into());
        own.login_command = Some("tmux".into());
    });
    set_props(&mut doc, web, |own| {
        own.user = Some(String::new());
        own.login_command = Some(String::new());
    });
    let r = doc.tree.resolve(web).unwrap();
    assert_eq!((r.user.value, r.user.from), (None, Source::Own));
    assert_eq!(
        (r.login_command.value, r.login_command.from),
        (None, Source::Own)
    );
}

#[test]
fn passphrase_belongs_to_the_node_of_the_key() {
    let (mut doc, prod, eu, web) = prod_eu_web();
    use_key(&mut doc, prod, "prod.key");
    run(
        &mut doc,
        secret(prod, SecretKind::Passphrase, Some("phrase")),
    );
    let passphrase = |doc: &Document| {
        let found = doc.tree.resolve(web).unwrap().passphrase;
        (found.value, found.from)
    };
    let Some(SecretSource::Saved(saved)) = doc.tree.get(prod).unwrap().own.passphrase else {
        panic!("the passphrase is not saved");
    };
    assert_eq!(
        passphrase(&doc),
        (Secret::Saved(saved), Source::Folder(prod))
    );

    // A passphrase without a key next to it opens nothing.
    set_props(&mut doc, eu, |own| own.passphrase = Some(SecretSource::Ask));
    assert_eq!(
        passphrase(&doc),
        (Secret::Saved(saved), Source::Folder(prod))
    );

    use_key(&mut doc, web, "web.key");
    assert!(matches!(
        doc.tree.resolve(web).unwrap().passphrase.value,
        Secret::Ask
    ));
}

#[test]
fn own_ask_stops_the_folder_password() {
    let (mut doc, prod, _, web) = prod_eu_web();
    save_password(&mut doc, prod, "one");
    set_props(&mut doc, web, |own| own.password = Some(SecretSource::Ask));
    let r = doc.tree.resolve(web).unwrap();
    assert!(matches!(r.password.value, Secret::Ask));
    assert_eq!(r.password.from, Source::Own);
}

/// The store decides by this whether a password still has to be saved.
#[test]
fn secrets_with_another_value_or_place_are_not_equal() {
    let (mut doc, _, eu, web) = prod_eu_web();
    let ids = [web, eu].map(|id| save_password(&mut doc, id, "one"));
    let with = |id, value: &str| -> Secrets { [(id, value.into())].into_iter().collect() };
    assert!(with(ids[0], "one") == with(ids[0], "one"));
    assert!(with(ids[0], "one") != with(ids[0], "two"));
    assert!(with(ids[0], "one") != with(ids[1], "one"));
}
