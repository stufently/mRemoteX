//! What each button does, and what the journal says about it.

use super::*;

#[gpui_kit::test]
async fn a_click_on_an_alert_brings_the_window_to_the_front(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    opened.click("alert-now", cx);
    let shown = cx.shown_system_notifications();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].title, strings::ALERT_TITLE);
    opened.says("Alert 1 given to Windows. CustomActivator: off", cx);
    opened.wait(8, cx);
    opened.says("Windows keeps 7 of our alerts", cx);

    let mut visual = VisualTestContext::from_window(opened.window, cx);
    visual.deactivate_window();
    cx.simulate_system_notification_response(SystemNotificationResponse {
        tag: shown[0].tag.clone(),
        action_id: None,
    });
    cx.run_until_parked();
    opened.says("CLICK on alert 1. Window active before it: no", cx);
    let is_active = |_, window: &mut Window, _: &mut App| window.is_window_active();
    assert!(cx.update_window(opened.window, is_active).unwrap());
    opened.wait(1, cx);
    opened.says("Window in front: yes", cx);
}

#[gpui_kit::test]
async fn a_later_alert_waits_ten_seconds(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    opened.click("alert-later", cx);
    opened.wait(9, cx);
    assert!(cx.shown_system_notifications().is_empty());
    opened.wait(1, cx);
    assert_eq!(cx.shown_system_notifications().len(), 1);
    opened.click("alerts-away", cx);
    assert!(cx.delivered_system_notifications().is_empty());
}

#[gpui_kit::test]
async fn a_new_taskbar_button_gets_its_number_again(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    let created = || Heard::ButtonCreated { posted: true };
    let numbers = || opened.system.numbers.borrow().clone();
    // The first button: there is no number yet.
    opened.events.send(created()).ok().unwrap();
    cx.run_until_parked();
    assert!(numbers().is_empty());
    opened.click("number-3", cx);
    opened.click("number-12", cx);
    opened.events.send(created()).ok().unwrap();
    cx.run_until_parked();
    assert_eq!(numbers(), [Some(3), Some(12), Some(12)]);
    opened.says("TaskbarButtonCreated came (posted)", cx);
    opened.system.error.set(Some("refused"));
    opened.click("no-number", cx);
    assert_eq!(numbers().last(), Some(&None));
    opened.says("ERROR. No number on the button: refused", cx);
}

#[gpui_kit::test]
async fn nothing_is_written_after_the_registry_is_clean(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    opened.click("activator", cx);
    assert!(opened.system.activator.get());
    opened.click("alert-now", cx);
    opened.says("CustomActivator: on", cx);
    // One that is on its way.
    opened.click("alert-later", cx);
    opened.system.error.set(Some("refused"));
    opened.click("clean", cx);
    opened.says("Not removed from the registry: refused", cx);
    // It can be tried again.
    opened.system.error.set(None);
    opened.click("clean", cx);
    assert!(opened.system.cleaned.get());
    assert!(cx.delivered_system_notifications().is_empty());
    opened.wait(10, cx);
    opened.click("alert-now", cx);
    opened.click("activator", cx);
    assert_eq!(cx.shown_system_notifications().len(), 1);
    assert!(!opened.system.activator.get());
}

#[gpui_kit::test]
async fn the_result_has_the_setting_and_the_journal(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    opened.click("alert-now", cx);
    opened.wait(5, cx);
    let problem = Heard::Problem(Problem::new("denied"));
    opened.events.send(problem).ok().unwrap();
    cx.run_until_parked();
    opened.click("copy-result", cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    let copied = copied.expect("nothing was copied");
    let lines: Vec<&str> = copied.lines().collect();
    assert!(lines.contains(&format!("System: {}", crate::system::os_version()).as_str()));
    assert!(lines.contains(&"Setting: DisabledForUser; state of the user: busy"));
    assert!(lines.contains(&"CustomActivator: off"));
    assert!(
        lines.contains(&"+5 s  ERROR from Windows: denied"),
        "{copied}"
    );
}

/// Whatever answers with an error, the tester sends no name of a folder. The number stays.
#[gpui_kit::test]
async fn no_error_brings_a_path_to_the_result(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    let error = "cannot open C:\\Users\\somebody\\x (0x80070005)";
    opened.system.error.set(Some(error));
    for button in ["alert-now", "number-3", "activator", "setting", "clean"] {
        opened.click(button, cx);
    }
    opened.wait(8, cx);
    opened.click("copy-result", cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    let copied = copied.expect("nothing was copied");
    let journal = opened.journal(cx);
    for text in [&copied, &journal] {
        assert!(!text.contains("somebody"), "{text}");
        let errors = text.lines().filter(|line| line.contains("0x80070005"));
        let setting = usize::from(text == &copied);
        assert_eq!(errors.count(), 5 + setting, "{text}");
    }
}

#[gpui_kit::test]
async fn a_screen_reader_finds_the_added_lines(cx: &mut TestAppContext) {
    let opened = Opened::new(cx).await;
    opened.click("changes", cx);
    VisualTestContext::from_window(opened.window, cx).simulate_accessibility_activation();
    let tree = |_, window: &mut Window, cx: &mut App| {
        window.render_frame(cx);
        window.debug_a11y_tree_json().expect("no tree")
    };
    let tree = cx.update_window(opened.window, tree).unwrap();
    for text in [strings::CHANGES_TITLE, "PermissionRequest", "settings.json"] {
        assert!(tree.contains(text), "{text}\n\n{tree}");
    }
}
