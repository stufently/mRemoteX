//! The size of the terminals and the place of the tabs.

use super::*;

impl Fixture {
    /// Lets the hidden terminals follow, one after the other.
    pub fn settle(&self, cx: &mut TestAppContext) {
        self.frame(cx);
        cx.executor().advance_clock(RESIZE_DELAY * 2);
        cx.run_until_parked();
        for _ in 0..self.main.read_with(cx, |main, _| main.tabs.len()) {
            cx.executor().advance_clock(RESIZE_PAUSE * 2);
            cx.run_until_parked();
        }
    }

    /// The sizes of all terminals, without repeated ones.
    pub fn sizes(&self, cx: &TestAppContext) -> Vec<GridSize> {
        self.main.read_with(cx, |main, _| {
            let mut sizes: Vec<_> = main.tabs.iter().map(|tab| tab.measure().1).collect();
            sizes.dedup();
            sizes
        })
    }

    pub fn grid(&self, cx: &TestAppContext) -> GridSize {
        self.main.read_with(cx, |main, _| main.grid)
    }

    /// Where the tab is, from the left edge of the bar, and whether all of it can be
    /// seen.
    pub fn place(&self, index: usize, cx: &TestAppContext) -> (f32, bool) {
        self.main.read_with(cx, |main, _| {
            let bar = main.tab_scroll.bounds();
            let tab = main.tab_scroll.bounds_for_item(index).unwrap();
            let left = tab.left() + main.tab_scroll.offset().x - bar.left();
            let right = left + tab.size.width;
            let seen = left >= px(-0.5) && right <= bar.size.width + px(0.5);
            (left.into(), seen)
        })
    }

    /// Another title for every tab, as after the login.
    pub fn set_titles(&self, title: &str, cx: &mut TestAppContext) {
        self.update(cx, |main, _, cx| {
            for tab in main.tabs.iter_mut() {
                tab.title = title.to_owned().into();
            }
            cx.notify();
        });
        self.frame(cx);
        self.frame(cx);
    }
}

#[gpui_kit::test]
async fn hidden_tabs_follow_the_size_and_closed_tabs_end(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    let connections: Vec<_> = (0..10).map(|_| server.accept().unwrap().0).collect();

    let sizes = |cx: &mut TestAppContext| {
        fixture.settle(cx);
        let grid = fixture.grid(cx);
        assert_eq!(fixture.sizes(cx), [grid]);
        grid
    };
    let wide = sizes(cx);
    assert_ne!(wide, FIRST_GRID);
    cx.simulate_window_resize(fixture.window, size(px(700.), px(500.)));
    let narrow = sizes(cx);
    assert!(narrow.cols < wide.cols && narrow.rows < wide.rows);

    // The keyboard reaches the application from the terminal and from the form.
    let active = |cx: &mut TestAppContext| fixture.main.read_with(cx, |main, _| main.tabs.active());
    assert_eq!(active(cx), Some(9));
    fixture.press("ctrl-tab", cx);
    assert_eq!(active(cx), Some(0));
    fixture.click("host", cx);
    fixture.press("ctrl-shift-tab", cx);
    assert_eq!(active(cx), Some(9));

    fixture.update(cx, |main, window, cx| {
        for _ in 0..10 {
            main.close_tab(0, window, cx);
        }
        assert_eq!(main.tabs.active(), None);
    });
    connections.into_iter().for_each(wait_for_end);
}

#[gpui_kit::test]
async fn the_first_terminals_have_the_size_of_the_window(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let mut grids = Vec::new();
    for (width, height) in [(1200., 800.), (990., 800.), (700., 500.)] {
        cx.simulate_window_resize(fixture.window, size(px(width), px(height)));
        fixture.frame(cx);
        let grid = fixture.grid(cx);
        grids.push(grid);

        // A message must not take room from the terminal: it goes on connecting.
        fixture.click("connect", cx);
        fixture.frame(cx);
        assert!(fixture.main.read_with(cx, |main, _| main.problem.is_some()));
        assert_eq!(fixture.grid(cx), grid);

        fixture.fill_form(port, cx);
        fixture.click("connect-many", cx);
        assert_eq!(fixture.sizes(cx), [grid]);
        fixture.settle(cx);
        assert_eq!(fixture.sizes(cx), [grid], "{width} x {height}");
        let resized = fixture
            .main
            .read_with(cx, |main, _| main.resizing.is_some());
        assert!(!resized, "no terminal had another size at any time");

        fixture.update(cx, |main, window, cx| {
            while main.tabs.len() > 0 {
                main.close_tab(0, window, cx);
            }
        });
        fixture.frame(cx);
        assert_eq!(fixture.grid(cx), grid, "without tabs again");
        for id in ["host", "port", "user"] {
            fixture.click(id, cx);
            fixture.press("ctrl-a", cx);
            fixture.press("backspace", cx);
        }
    }
    assert!(!grids.contains(&FIRST_GRID), "{grids:?}");
    grids.dedup();
    assert_eq!(grids.len(), 3);
}

#[gpui_kit::test]
async fn every_terminal_settles_after_a_resize(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
    fixture.settle(cx);
    cx.simulate_window_resize(fixture.window, size(px(900.), px(800.)));
    fixture.settle(cx);
    let left = fixture.update(cx, |main, _, cx| main.settle_one_tab(cx));
    assert!(!left);
}
