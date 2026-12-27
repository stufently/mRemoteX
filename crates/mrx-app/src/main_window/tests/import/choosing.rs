//! Which file it is. Reading it does not stop the window.

use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

use super::*;

/// Files whose name begins with "slow" wait until the sender is used or dropped.
fn slow_disk(fixture: &Fixture, cx: &mut TestAppContext) -> Sender<()> {
    use_computer(fixture.dir.path(), cx);
    let (go_on, wait) = channel();
    let wait = Mutex::new(wait);
    let mut computer = cx.update(|cx| cx.global::<Computer>().clone());
    computer.read = Arc::new(move |path| {
        let name = path.file_name().unwrap().to_str().unwrap();
        if name.starts_with("slow") {
            let _ = wait.lock().unwrap().recv();
        }
        std::fs::read(path)
    });
    cx.set_global(computer);
    go_on
}

fn begin(fixture: &Fixture, path: &Path, cx: &mut TestAppContext) {
    fixture.replace_text("import-file", path.to_str().unwrap(), cx);
    fixture.press("enter", cx);
    fixture.shows(&[strings::READING_FILE], cx);
}

#[gpui_kit::test]
async fn the_window_works_while_a_file_is_read(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let go_on = slow_disk(&fixture, cx);
    let slow = fixture.file("slow.xml", STANDARD);
    let other = fixture.file(
        "other.xml",
        &with_nodes(&node("new", "SSH2", "192.0.2.40", "")),
    );
    fixture.open_import(OriginSource::MremoteNg, cx);
    fixture.wait_for_import(cx);
    begin(&fixture, &slow, cx);
    assert!(fixture.is_off("import-submit", cx));
    // Another file is chosen meanwhile.
    fixture.name_file(&other, cx);
    fixture.shows(&["Will be added: 1 folder, 3 servers"], cx);
    go_on.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    cx.run_until_parked();
    fixture.shows(&["Will be added: 1 folder, 3 servers"], cx);

    begin(&fixture, &slow, cx);
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx) && fixture.import_window(cx).is_none());
    assert!(fixture.close(cx));
}

/// What is on the screen must be about the file whose name is there.
#[gpui_kit::test]
async fn another_name_ends_the_preview(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.type_into("import-file", "x", cx);
    fixture.does_not_show(&["Will be added"], cx);
    fixture.shows(&[strings::PRESS_ENTER_TO_READ], cx);
    assert!(fixture.is_off("import-submit", cx));
    // Going on to the next field is as good as Enter.
    fixture.press("tab", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["There is no such file."], cx);
}

#[gpui_kit::test]
async fn a_file_that_cannot_be_read_says_why(cx: &mut TestAppContext) {
    let fixture = Fixture::importing("<html/>", cx).await;
    let not_ours = crate::import::ReadError::MremoteNg(mrx_import::OpenError::NotConfCons);
    fixture.shows(&[&strings::read_error(not_ours)], cx);
    fixture.name_file(&fixture.file("cut.xml", &STANDARD[..700]), cx);
    fixture.shows(&["Nothing can be imported: "], cx);
    assert!(fixture.is_off("import-submit", cx) && !fixture.has("import-report", cx));
    // As Windows copies it.
    let path = fixture.file("good.xml", STANDARD);
    let quoted = PathBuf::from(format!(" \"{}\"", path.display()));
    fixture.name_file(&quoted, cx);
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
}

#[gpui_kit::test]
async fn the_usual_file_is_there_at_once(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    use_computer(fixture.dir.path(), cx);
    std::fs::create_dir_all(fixture.dir.path().join("roaming/mRemoteNG")).unwrap();
    let path = fixture.file("roaming/mRemoteNG/confCons.xml", STANDARD);
    fixture.open_import(OriginSource::MremoteNg, cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
    assert_eq!(PathBuf::from(fixture.value_of("import-file", cx)), path);

    // Or the one from the window of the system.
    let other = fixture.file(
        "other.xml",
        &with_nodes(&node("new", "SSH2", "192.0.2.40", "")),
    );
    for chosen in [None, Some(vec![other.clone()])] {
        fixture.click("import-browse", cx);
        assert!(cx.did_prompt_for_paths());
        let is_new = chosen.is_some();
        cx.simulate_path_prompt_response(|_| chosen);
        cx.run_until_parked();
        fixture.wait_for_import(cx);
        let servers = if is_new { 3 } else { 2 };
        fixture.shows(
            &[&format!("Will be added: 1 folder, {servers} servers")],
            cx,
        );
    }
    assert_eq!(PathBuf::from(fixture.value_of("import-file", cx)), other);
}
