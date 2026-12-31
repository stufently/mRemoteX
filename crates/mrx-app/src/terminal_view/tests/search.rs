//! What stops a search, and what is drawn of it.

use gpui_kit::TestAppContext;
use mrx_term::SearchDirection;

use super::*;

const NEEDLE: &str = "needle";

/// The needle is above the screen.
async fn searching(cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::new(cx).await;
    fixture.output(NEEDLE);
    fixture.output(&format!("\r\n{}", "line".repeat(10)).repeat(200));
    fixture.frame(cx);
    fixture
}

impl Fixture {
    fn state(&self) -> (Option<String>, usize) {
        let model = self.shared.model.lock();
        (model.selected_text(), model.scrolled_lines())
    }
}

/// Nothing else can run between the start of the search and what stops it.
#[gpui_kit::test]
async fn a_search_that_nobody_wants_changes_nothing(cx: &mut TestAppContext) {
    type Stop = fn(&mut TerminalView, &mut Context<TerminalView>);
    let stops: [(&str, Stop); 4] = [
        ("closing", |view, _| view.end_search()),
        ("typing", |view, cx| view.send(b"x".to_vec(), cx)),
        ("another text", |view, cx| {
            view.search_for(String::new(), SearchDirection::Older, cx)
        }),
        ("the mouse", |view, _| view.select(1, view.mouse.last)),
    ];
    for (name, stop) in stops {
        let fixture = searching(cx).await;
        fixture.update(cx, |view, _, cx| {
            view.update(cx, |view, cx| {
                view.search_for(NEEDLE.into(), SearchDirection::Older, cx);
                stop(view, cx);
            });
        });
        assert_eq!(fixture.state(), (None, 0), "{name}");
    }
}

#[gpui_kit::test]
async fn typing_goes_back_from_a_match_to_the_last_lines(cx: &mut TestAppContext) {
    let fixture = searching(cx).await;
    fixture.update(cx, |view, _, cx| {
        view.update(cx, |view, cx| {
            view.search_for(NEEDLE.into(), SearchDirection::Older, cx)
        });
    });
    let (text, scrolled) = fixture.state();
    assert_eq!(text.as_deref(), Some(NEEDLE));
    assert!(scrolled > 0);
    assert_eq!(fixture.press(&["enter"], cx), "\r");
    assert_eq!(fixture.state(), (None, 0));
}

/// The text that somebody has selected is no match, and stays while there is none.
#[gpui_kit::test]
async fn a_selection_of_a_person_stays_until_a_match(cx: &mut TestAppContext) {
    let fixture = searching(cx).await;
    fixture
        .visual(cx)
        .simulate_click(Fixture::INSIDE, Default::default());
    fixture.update(cx, |view, _, cx| {
        view.update(cx, |view, cx| {
            let place = view.mouse.last;
            view.select(2, place);
            view.mouse.selecting = None;
            // The second one comes before the first has found nothing.
            for text in ["nothing", "nothing more"] {
                view.search_for(text.into(), SearchDirection::Older, cx);
            }
        });
    });
    let selected = fixture.state().0;
    assert!(selected.is_some());
    for text in ["nothing at all", NEEDLE] {
        assert_eq!(fixture.state().0, selected);
        fixture.update(cx, |view, _, cx| {
            view.update(cx, |view, cx| {
                view.search_for(text.into(), SearchDirection::Older, cx)
            });
        });
    }
    let find = |text: &'static str, cx: &mut TestAppContext| {
        fixture.update(cx, |view, _, cx| {
            view.update(cx, |view, cx| {
                view.search_for(text.into(), SearchDirection::Older, cx)
            });
        });
        fixture.state().0
    };
    assert_eq!(fixture.state().0.as_deref(), Some(NEEDLE));
    // It comes back when another text has no match, but not to other lines.
    assert_eq!(find("nothing", cx), selected);
    find(NEEDLE, cx);
    fixture.output("\r\n");
    assert_eq!(find("nothing", cx), None);
    // Without the field the match is a selection as every other.
    find(NEEDLE, cx);
    fixture.update(cx, |view, _, cx| {
        view.update(cx, |view, _| view.end_search())
    });
    assert_eq!(find("nothing", cx).as_deref(), Some(NEEDLE));
}

#[gpui_kit::test]
async fn matches_and_the_selected_one_look_different(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.output("ab ab ab");
    fixture.update(cx, |view, _, cx| {
        view.update(cx, |view, cx| {
            view.search_on("ab".into(), SearchDirection::Older, cx)
        });
    });
    let colors = |cx: &mut TestAppContext| {
        fixture.frame(cx);
        fixture.view.read_with(cx, |view, _| {
            let runs = view.screen.lines[0].iter();
            runs.map(|run| run.style.bg).collect::<Vec<_>>()
        })
    };
    let [first, space, second, _, selected] = colors(cx)[..] else {
        panic!("other runs");
    };
    assert_eq!(first, second);
    assert!(first != space && selected != space && first != selected);
    // Without the field only the selection is left.
    fixture.update(cx, |view, _, cx| {
        view.update(cx, |view, _| view.end_search())
    });
    assert_eq!(colors(cx), [space, selected]);
}

/// A search can have the model for long, and lets it go when nobody wants it any more.
#[gpui_kit::test]
async fn input_does_not_wait_for_the_end_of_a_search(cx: &mut TestAppContext) {
    type Input = fn(&Fixture, &mut TestAppContext);
    let inputs: [(&str, Input); 4] = [
        ("a key", |fixture, cx| {
            fixture.press(&["x"], cx);
        }),
        ("the mouse", |fixture, cx| {
            fixture.click(MouseButton::Left, cx)
        }),
        ("a paste", |fixture, cx| {
            fixture.update(cx, |view, window, cx| {
                view.update(cx, |view, cx| view.paste_text("x".into(), window, cx))
            })
        }),
        ("an answer about a paste", |fixture, cx| {
            fixture.update(cx, |view, window, cx| {
                view.update(cx, |view, cx| {
                    view.paste_confirmed("x".into(), true, window, cx)
                })
            })
        }),
    ];
    for (name, input) in inputs {
        let fixture = Fixture::new(cx).await;
        let current = fixture.update(cx, |view, _, cx| {
            view.update(cx, |view, cx| {
                view.search_soon(NEEDLE.into(), cx);
                view.searching.current.clone()
            })
        });
        let (shared, number) = (fixture.shared.clone(), current.load(Ordering::Relaxed));
        let (has_model, wait) = std::sync::mpsc::channel();
        let search = std::thread::spawn(move || {
            let _model = shared.model.lock();
            has_model.send(()).unwrap();
            let start = Instant::now();
            while current.load(Ordering::Relaxed) == number {
                if start.elapsed() > Duration::from_secs(5) {
                    return false;
                }
                std::thread::yield_now();
            }
            true
        });
        wait.recv().unwrap();
        input(&fixture, cx);
        assert!(search.join().unwrap(), "{name}");
    }
}
