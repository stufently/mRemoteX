//! The window while its data is read, and without it.

use std::sync::mpsc::channel;

use mrx_store::{NoProtector, OpenError};

use super::*;
use crate::start::Opening;

#[gpui_kit::test]
async fn a_damaged_key_file_is_shown_and_kept(cx: &mut TestAppContext) {
    let fixture = Fixture::with_store(Some("{ damaged"), cx).await;
    let path = fixture.dir.path().join("known_hosts.json");
    let shown = fixture.unusable(cx).unwrap();
    assert!(
        shown.contains(fixture.dir.path().to_str().unwrap()),
        "{shown}"
    );
    assert!(shown.contains("known_hosts.json is damaged"), "{shown}");

    fixture.fill_form(22, cx);
    fixture.click("connect", cx);
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ damaged");
}

#[gpui_kit::test]
async fn nothing_connects_before_the_data_is_read(cx: &mut TestAppContext) {
    let (go_on, wait) = channel();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_owned();
    let opening = Opening::new(folder.clone(), move || {
        let _ = wait.recv();
        mrx_store::open(&folder, Arc::new(NoProtector))
    });
    let fixture = Fixture::open(dir, opening.unwrap(), cx).await;
    let (_server, port) = silent_server();
    let look = |cx: &mut TestAppContext| {
        fixture.main.read_with(cx, |main, cx| {
            let secret = main.form.read(cx).secret_len(cx);
            (main.tabs.len(), secret, main.hint().to_string())
        })
    };
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    fixture.click("connect-many", cx);
    let (tabs, secret, hint) = look(cx);
    assert_eq!((tabs, secret), (0, 7), "the form stays as it is");
    assert!(hint.starts_with("Reading your data"), "{hint}");
    assert!(
        hint.contains(fixture.dir.path().to_str().unwrap()),
        "{hint}"
    );
    assert_eq!(fixture.unusable(cx), None);

    go_on.send(()).unwrap();
    fixture.wait_until(cx, |main| matches!(main.keys, KnownKeys::Ready(_)));
    assert_eq!(look(cx), (0, 7, strings::START_HINT.to_owned()));
    fixture.click("connect", cx);
    let (tabs, secret, _) = look(cx);
    assert_eq!((tabs, secret), (1, 0));
}

/// The disk was so slow that the window came first.
#[gpui_kit::test]
async fn a_folder_that_turns_out_to_be_in_use_is_not_used(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let in_use = || Err(OpenError::InUse { pid: None });
    let opening = Opening::new(dir.path().to_owned(), in_use).unwrap();
    let fixture = Fixture::open(dir, opening, cx).await;
    fixture.wait_until(cx, |main| matches!(main.keys, KnownKeys::Unusable(_)));
    let shown = fixture.unusable(cx).unwrap();
    assert_eq!(shown, strings::DATA_FOLDER_IN_USE);
    fixture.fill_form(22, cx);
    fixture.click("connect", cx);
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 0);
}
