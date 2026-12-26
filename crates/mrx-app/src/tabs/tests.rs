use super::*;

fn tabs(names: &str) -> TabList<char> {
    let mut tabs = TabList::default();
    names.chars().for_each(|name| tabs.push(name));
    tabs
}

#[test]
fn tabs_wrap_in_visible_order() {
    let mut tabs = tabs("abc");
    assert_eq!(tabs.active(), Some(2), "a new tab is shown");
    let mut walk = |step: fn(&mut TabList<char>)| {
        step(&mut tabs);
        tabs.active()
    };
    assert_eq!([0; 4].map(|_| walk(TabList::next)), [0, 1, 2, 0].map(Some));
    assert_eq!([0; 4].map(|_| walk(TabList::prev)), [2, 1, 0, 2].map(Some));
}

#[test]
fn moved_tabs_keep_ctrl_tab_order() {
    let mut tabs = tabs("abcd");
    tabs.activate(1);
    for (from, to, order) in [
        (3, 0, "dabc"),
        (2, 0, "bdac"),
        (0, 3, "dacb"),
        (1, 2, "dcab"),
        (4, 0, "dcab"),
        (0, 4, "dcab"),
    ] {
        tabs.move_tab(from, to);
        assert_eq!(tabs.iter().collect::<String>(), order);
        assert_eq!(tabs.active_tab(), Some(&'b'), "{order}");
    }
    let mut walk = String::new();
    for _ in 0..4 {
        tabs.next();
        walk.extend(tabs.active_tab());
    }
    assert_eq!(walk, "dcab", "as they stand in the bar");
}

#[test]
fn closing_active_tab_selects_neighbour() {
    let mut tabs = tabs("abcd");
    tabs.prev();
    // The tab that takes the place of the closed one.
    assert_eq!(tabs.close(2), Some('c'));
    assert_eq!(tabs.active(), Some(2));
    // There is none after the last one.
    assert_eq!(tabs.close(2), Some('d'));
    assert_eq!(tabs.active(), Some(1));
    // Another tab closes: the same one stays active.
    assert_eq!(tabs.close(0), Some('a'));
    assert_eq!(tabs.active(), Some(0));
    assert_eq!(tabs.close(1), None);
    assert_eq!(tabs.active(), Some(0));
}

#[test]
fn closing_last_tab_leaves_none() {
    let mut tabs = tabs("a");
    assert_eq!(tabs.active(), Some(0));
    assert_eq!(tabs.close(0), Some('a'));
    assert_eq!(tabs.active(), None);
    tabs.next();
    tabs.prev();
    assert_eq!(tabs.active(), None);
    assert_eq!(tabs.close(0), None);
}

#[test]
fn titles_are_short_and_visible() {
    assert_eq!(tab_title("admin@web: ~").as_deref(), Some("admin@web: ~"));
    let hostile = " a\x1b[31m\u{9b}\u{202e}b\r\nc\u{200b} ";
    assert_eq!(tab_title(hostile).as_deref(), Some("a[31mb  c"));
    let isolates = "a\u{2066}b\u{2067}c\u{2068}d\u{2069}";
    assert_eq!(tab_title(isolates).as_deref(), Some("abcd"));
    // Tags are copies of ASCII that nobody sees.
    assert_eq!(tab_title("a\u{e0041}b").as_deref(), Some("ab"));
    assert_eq!(tab_title("\x07 \u{feff}"), None);
    let long = tab_title(&"ж".repeat(1000)).unwrap();
    assert_eq!(long, format!("{}…", "ж".repeat(MAX_TITLE)));
}
