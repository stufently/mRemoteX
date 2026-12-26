//! The load test and its report.

use super::*;

impl Fixture {
    pub fn report(&self, cx: &mut TestAppContext) -> String {
        self.click("copy-report", cx);
        cx.read_from_clipboard().unwrap().text().unwrap()
    }
}

#[gpui_kit::test]
async fn the_report_names_nobody(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    let report = fixture.report(cx);
    assert!(report.contains("Connected tabs: 0\n"), "{report}");
    fixture.say_connected(cx);
    let report = fixture.report(cx);
    let build = format!("\nBuild: {}\n", strings::build());
    assert!(report.contains(&build), "{report}");
    assert!(report.contains("Connected tabs: 1\n"), "{report}");
    assert!(!report.contains("Private Bytes now: none"), "{report}");
    for secret in ["127.0.0.1", "admin", "hunter2"] {
        assert!(!report.contains(secret), "{report}");
    }
}

#[gpui_kit::test]
async fn the_report_does_not_catch_old_sizes_of_hidden_tabs(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    fixture.say_connected(cx);
    fixture.settle(cx);

    cx.simulate_window_resize(fixture.window, size(px(700.), px(500.)));
    fixture.frame(cx);
    let (cols, hidden) = fixture.main.read_with(cx, |main, _| {
        let hidden = main.tabs.iter().next().unwrap().measure().1;
        (main.grid.cols, hidden.cols)
    });
    assert!(hidden > cols, "the hidden tabs follow later");
    let report = fixture.report(cx);
    for name in ["Narrowest", "Widest"] {
        let line = format!("{name} terminal (columns): {cols}\n");
        assert!(report.contains(&line), "{report}");
    }
}

#[gpui_kit::test]
async fn closing_a_tab_ends_only_its_own_flood(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    fixture.say_connected(cx);
    fixture.update(cx, |main, window, cx| {
        main.start_flood(cx);
        let is_running = |main: &MainWindow| main.flood.as_ref().unwrap().is_running();
        assert!(is_running(main));
        // The flood is in the last tab. This is the one before it.
        main.close_tab(8, window, cx);
        assert!(is_running(main));
        main.close_tab(8, window, cx);
        assert!(!is_running(main));
        assert_eq!(main.tabs.len(), 8);
    });
}
