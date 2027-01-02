//! The menu "+", and local tabs of the last time.

use mrx_core::SavedTab;

use super::restoring::saved;
use super::shell_fixture::shell;
use super::*;

#[gpui_kit::test]
async fn the_menu_opens_a_shell_in_a_tab(cx: &mut TestAppContext) {
    let (fixture, searches) = Fixture::with_searches(tempfile::tempdir().unwrap(), cx).await;
    fixture.click("first-shell", cx);
    assert_eq!(fixture.menu(cx), [strings::LOOKING_FOR_SHELLS]);
    // The open menu fills.
    let ubuntu = shell("wsl:Ubuntu", "Ubuntu\u{202e}");
    searches.answer(vec![shell("cmd", "Command Prompt"), ubuntu], cx);
    let names = ["Command Prompt", "WSL: Ubuntu\u{fffd}"];
    assert_eq!(fixture.menu(cx), names);
    fixture.choose_item(names[0], cx);
    assert_eq!(fixture.state(0, cx), "connected");
    // The same menu at the tabs.
    fixture.click("new-shell", cx);
    assert_eq!(fixture.menu(cx), names);
    fixture.choose_item(names[1], cx);
    assert_eq!(fixture.titles(cx), names);
    assert_eq!(fixture.active(cx), Some(1));
    let line = fixture.attach_shell(1, cx);
    fixture.press("x", cx);
    assert_eq!(line.take(), "x", "the terminal has the keyboard");
    // No question, and nothing in the tree.
    assert!(!fixture.has_dialog(cx));
    assert!(fixture.rows(cx).is_empty());
    let expected = ["cmd", "wsl:Ubuntu"].map(|id| SavedTab::Local(id.into()));
    let dir = fixture.quit(cx);
    assert_eq!(saved(dir.path()).tabs, expected);
}

#[gpui_kit::test]
async fn a_computer_without_shells_says_so(cx: &mut TestAppContext) {
    let (fixture, searches) = Fixture::with_searches(tempfile::tempdir().unwrap(), cx).await;
    searches.answer(Vec::new(), cx);
    fixture.click("first-shell", cx);
    assert_eq!(fixture.menu(cx), [strings::NO_SHELLS]);
    fixture.choose_item(strings::NO_SHELLS, cx);
    assert_eq!(fixture.tabs(cx), 0);
    assert_eq!(fixture.problem(cx), None);
}

/// Ten tabs must not start ten shells at once.
#[gpui_kit::test]
async fn restored_local_tabs_start_when_they_are_shown(cx: &mut TestAppContext) {
    let tabs = ["cmd", "cmd", "gone"].map(|id| SavedTab::Local(id.into()));
    let (fixture, searches) = Fixture::with_tabs(tabs.to_vec(), cx).await;
    let states = |cx: &TestAppContext| [0, 1, 2].map(|index| fixture.state(index, cx));
    assert_eq!(fixture.titles(cx), ["cmd", "cmd", "gone"]);
    // Nobody knows yet whether there is such a shell. This is no reason to say that it is gone.
    assert_eq!(states(cx), ["connecting", "waiting", "waiting"]);
    assert_eq!(searches.count(), 1, "one search is enough");
    searches.answer(vec![shell("cmd", "Command Prompt")], cx);
    let names = ["Command Prompt", "Command Prompt", "gone"];
    assert_eq!(fixture.titles(cx), names);
    fixture.wait(TICK * 5, cx);
    assert_eq!(states(cx), ["connected", "waiting", "waiting"]);

    fixture.press("ctrl-tab", cx);
    assert_eq!(states(cx), ["connected", "connected", "waiting"]);
    // A shell that is not in the list is looked for once more.
    fixture.click_tab(2, cx);
    assert_eq!(fixture.state(2, cx), "connecting");
    searches.answer(vec![shell("cmd", "Command Prompt")], cx);
    assert_eq!(states(cx), ["connected", "connected", "ended"]);
    assert_eq!(fixture.reasons(cx), ["gone is not installed any more"]);
    let line = "gone is not installed any more. Press Enter to try again, Ctrl+D to close the tab.";
    assert_eq!(fixture.last_line(2, cx), line);
    // Only the first time: what has ended waits for a person.
    fixture.press("ctrl-tab", cx);
    fixture.press("ctrl-shift-tab", cx);
    assert_eq!((fixture.state(2, cx), searches.count()), ("ended", 0));
    // It has come back meanwhile.
    fixture.press_enter_later(cx);
    searches.answer(vec![shell("gone", "Here again")], cx);
    assert_eq!(fixture.state(2, cx), "connected");
    let dir = fixture.quit(cx);
    assert_eq!(saved(dir.path()).tabs, tabs);
}

/// Somebody can change the file while the program is closed.
#[gpui_kit::test]
async fn a_program_from_the_file_never_starts(cx: &mut TestAppContext) {
    let program = shell("", "").program;
    let path = program.to_str().unwrap().to_owned();
    let id = format!("{path}\u{1b}[2J\u{202e}");
    let tabs = [path.clone(), id].map(SavedTab::Local);
    let (fixture, searches) = Fixture::with_tabs(tabs.to_vec(), cx).await;
    for index in 0..2 {
        // The first one is on the screen since the start.
        fixture.click_tab(index, cx);
        assert_eq!(fixture.state(index, cx), "connecting");
        searches.answer(vec![shell("cmd", "Command Prompt")], cx);
        assert_eq!(fixture.state(index, cx), "ended");
    }
    let reasons = fixture.reasons(cx);
    assert_eq!(reasons[0], format!("{path} is not installed any more"));
    let hidden = format!("{path}\u{fffd}[2J\u{fffd} is not installed any more");
    assert_eq!(reasons[1], hidden);
}

/// A shell of this computer needs no keys of servers.
#[gpui_kit::test]
async fn a_shell_starts_without_the_host_keys(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let json = r#"{"version":1,"hosts":[{"host":"a","port":22,"key":"no key"}]}"#;
    std::fs::write(dir.path().join("known_hosts.json"), json).unwrap();
    let (fixture, searches) = Fixture::with_searches(dir, cx).await;
    let has_keys = |main: &MainWindow, _: &App| main.stage.keys().is_some();
    assert!(!fixture.main.read_with(cx, has_keys));
    searches.answer(vec![shell("cmd", "Command Prompt")], cx);
    fixture.click("first-shell", cx);
    fixture.choose_item("Command Prompt", cx);
    assert_eq!(fixture.state(0, cx), "connected");
    // Nor when it starts again.
    fixture.update(cx, |main, window, cx| {
        let id = main.tabs.active_tab().unwrap().id;
        main.on_shell_end(id, None, window, cx);
    });
    assert_eq!(fixture.state(0, cx), "ended");
    fixture.press_enter_later(cx);
    assert_eq!(fixture.state(0, cx), "connected");
}

/// A console of Windows begins with the path of the shell as its title.
#[gpui_kit::test]
async fn the_title_is_not_the_path_of_the_shell(cx: &mut TestAppContext) {
    let shell = shell("cmd", "Command Prompt");
    let program = shell.program.to_str().unwrap().to_uppercase();
    let fixture = Fixture::with_shell(shell, cx).await;
    fixture.attach_shell(0, cx);
    let mut title = |text: &str| {
        fixture.update(cx, |main, _, _| {
            let tab = main.tabs.iter_mut().next().unwrap();
            tab.show(&format!("\x1b]0;{text}\x07"));
            tab.update_title();
            tab.title.to_string()
        })
    };
    assert_eq!(title(&program), "Command Prompt");
    assert_eq!(title(&format!("{program} - ping")), "Command Prompt - ping");
    assert_eq!(title("user@host: ~"), "user@host: ~");
    // The next shell has no title of the last one.
    fixture.update(cx, |main, window, cx| {
        let id = main.tabs.active_tab().unwrap().id;
        main.on_shell_end(id, None, window, cx);
        main.reconnect(id, window, cx);
    });
    assert_eq!(fixture.titles(cx), ["Command Prompt"]);
}
