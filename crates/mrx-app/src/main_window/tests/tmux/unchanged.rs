//! A poll comes every three seconds for days, so it must cost nothing when nothing has changed.

use std::cell::Cell;

use super::listed::PAUSE;
use super::*;
use crate::main_window::stage::Stage;

#[gpui_kit::test]
async fn the_same_answer_draws_and_saves_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let wire = fixture.shell(id, cx);
    let tmux = Tmux {
        clients: vec![(99, 3)],
        ..Tmux::new(&[(3, "billing"), (7, "invoices")])
    };
    let tmux = tmux.hook(300, "claude", "blocked:question", 20);
    wire.find(&tmux, cx);
    let (_, shown) = fixture.client("invoices", 4711, &tmux, cx);
    fixture.wait(PAUSE, cx);
    wire.find(&tmux, cx);
    while let Some(job) = jobs.next() {
        job.send(Ok(())).unwrap();
        fixture.wait(PAUSE, cx);
        wire.find(&tmux, cx);
    }

    let changes = Rc::new([const { Cell::new(0) }; 3]);
    let (sessions, agents) = (fixture.sessions(cx), fixture.agents(cx));
    let tree = fixture.main.read_with(cx, |main, _| match &main.stage {
        Stage::Open { side, .. } => side.tree.clone(),
        Stage::Starting(_) => panic!("the data is not open"),
    });
    cx.update(|cx| {
        let seen = changes.clone();
        cx.observe(&sessions, move |_, _| seen[0].set(seen[0].get() + 1))
            .detach();
        let seen = changes.clone();
        cx.observe(&tree, move |_, _| seen[1].set(seen[1].get() + 1))
            .detach();
        let seen = changes.clone();
        cx.observe(&agents, move |_, _| seen[2].set(seen[2].get() + 1))
            .detach();
    });
    let counted = || (changes[0].get(), changes[1].get(), changes[2].get());
    for poll in 1..=5 {
        fixture.wait(PAUSE, cx);
        // Each answer has another mark, and another time.
        let now = tmux.now + 3 * poll;
        wire.find(
            &Tmux {
                now,
                ..tmux.clone()
            },
            cx,
        );
    }
    assert_eq!(counted(), (0, 0, 0));
    assert!(jobs.next().is_none(), "nothing to save");

    // Somebody has opened a window. The question before an end counts them, the tree does not.
    fixture.wait(PAUSE, cx);
    wire.find(
        &Tmux {
            windows: 2,
            ..tmux.clone()
        },
        cx,
    );
    assert_eq!(counted(), (1, 0, 0));
    fixture.wait(PAUSE, cx);
    let less = Tmux::new(&[(3, "billing")]).hook(300, "claude", "blocked:question", 20);
    wire.find(&less, cx);
    assert_eq!(counted(), (2, 1, 0));
    assert_eq!(shown.polls(), 0);
}
