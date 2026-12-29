//! Ending a session from the tree. It cannot be undone, so the command goes to one session, once.

use super::listed::{PAUSE, listed};
use super::*;

const TWO: [(u32, &str); 2] = [(3, "billing"), (7, "invoices")];

pub fn tmux() -> Tmux {
    Tmux {
        clients: vec![(98, 7), (99, 7)],
        windows: 3,
        ..Tmux::new(&TWO)
    }
}

/// What tmux says after the command.
pub fn said(what: &str, error: &str) -> impl Fn(&str) -> Answer + use<> {
    let (what, error) = (what.to_owned(), error.to_owned());
    move |n| {
        Ok(ExecOutput {
            stdout: format!("{n}BEGIN\n{}{n}END\n", what.replace('~', n)).into(),
            stderr: format!("{n}R\n{error}{n}END\n").into(),
            status: Some(0),
        })
    }
}

impl Fixture {
    fn end_session(&self, name: &str, cx: &mut TestAppContext) {
        self.choose_in_menu(name, strings::END_SESSION, cx);
        assert!(self.has("end-agree", cx));
        self.choose("end-agree", cx);
    }
}

#[gpui_kit::test]
async fn the_question_says_what_goes(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = listed(&tmux(), cx).await;
    let port = server.local_addr().unwrap().port();
    for no in ["enter", "escape", "ask-cancel"] {
        fixture.choose_in_menu("invoices, in use", strings::END_SESSION, cx);
        let texts = fixture.texts(cx);
        for text in [
            "End the session \"invoices\"?",
            "It is on the server \"web-01\" and has 3 windows.",
            "2 other connections show this session now.",
            &format!("invoices on admin@127.0.0.1:{port}"),
        ] {
            assert!(texts.contains(text), "{text}\n\n{texts}");
        }
        // Too fast: the question has only just appeared.
        fixture.click("end-agree", cx);
        assert!(fixture.has_dialog(cx));
        match no {
            "ask-cancel" => fixture.choose(no, cx),
            key => fixture.press(key, cx),
        }
        assert!(!fixture.has_dialog(cx), "{no}");
        assert_eq!(wire.polls(), 0, "{no}");
    }
    fixture.choose_in_menu("billing", strings::END_SESSION, cx);
    assert!(!fixture.texts(cx).contains("other connection"));
    fixture.press("escape", cx);

    // The name is a text of somebody on the server.
    fixture.wait(PAUSE, cx);
    wire.find(&Tmux::new(&[(3, "bil\u{202e}ling")]), cx);
    fixture.choose_in_menu("bil\u{fffd}ling", strings::END_SESSION, cx);
    let is_safe = |text: &str, cx: &mut TestAppContext| {
        let shown = fixture.texts(cx) + &fixture.accessibility_tree(cx);
        assert!(shown.contains(text), "{text}");
        assert!(!shown.contains('\u{202e}'), "{text}");
    };
    is_safe("End the session \"bil\u{fffd}ling\"?", cx);
    fixture.choose("end-agree", cx);
    wire.find(&Tmux::new(&[(3, "bil\u{202e}ling")]), cx);
    wire.answer(Err(ExecError::Lost), cx);
    is_safe("bil\u{fffd}ling", cx);
    assert!(fixture.accessibility_tree(cx).contains("It is not known"));
}

#[gpui_kit::test]
async fn the_command_is_for_this_session_and_comes_once(cx: &mut TestAppContext) {
    let refused = "server refused\n";
    type Say = Box<dyn Fn(&str) -> Answer>;
    let unknown = "It is not known whether the session \"billing\" has ended.";
    let cases: [(Say, &str); 7] = [
        (
            Box::new(said("~R0\n", "")),
            "The session \"billing\" has ended.",
        ),
        // Another one has the number by now, and stays.
        (
            Box::new(said("~GONE\n~R0\n", "")),
            "The session \"billing\" has ended.",
        ),
        (Box::new(said("~R1\n", refused)), unknown),
        (Box::new(|_| Err(ExecError::Timeout)), unknown),
        (Box::new(|_| Err(ExecError::Lost)), unknown),
        (Box::new(|_| Err(ExecError::TooLong)), unknown),
        (
            Box::new(|_| Err(ExecError::NoChannel)),
            "The session \"billing\" was not ended",
        ),
    ];
    for (say, text) in cases {
        let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
        // One command at a time: this waits for the poll, and then for one of its own.
        fixture.wait(PAUSE, cx);
        fixture.end_session("billing", cx);
        for _ in 0..2 {
            assert_eq!(wire.polls(), 1);
            assert!(!wire.polls.borrow()[0].script.contains("kill-session"));
            wire.find(&tmux(), cx);
        }
        let (mark, script) = {
            let polls = wire.polls.borrow();
            (polls[0].mark.clone(), polls[0].script.clone())
        };
        assert!(script.contains("kill-session -t $3'"), "{script}");
        for part in [
            "{pid},812}",
            "{start_time},1798300000}",
            "{session_created},1798300100}",
        ] {
            assert!(script.contains(part), "{part}\n{script}");
        }
        // And the next poll for this.
        fixture.wait(PAUSE * 2, cx);
        assert_eq!(wire.polls(), 1);
        wire.answer_next(say(&mark), cx);
        let shown = fixture.accessibility_tree(cx).replace("\\\"", "\"");
        assert!(shown.contains(text), "{text}");
        for _ in 0..3 {
            for poll in wire.polls.borrow().iter() {
                assert!(!poll.script.contains("kill-session"), "{text}");
            }
            // Only an answer takes the row away.
            assert!(fixture.has_row("billing", cx));
            wire.find(&tmux(), cx);
            fixture.wait(PAUSE, cx);
        }
    }
}

/// The second one waits, and neither loses its answer.
#[gpui_kit::test]
async fn two_sessions_end_in_turn(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
    fixture.end_session("billing", cx);
    fixture.end_session("invoices, in use", cx);
    for (name, target) in [("billing", "$3'"), ("invoices", "$7'")] {
        assert_eq!(wire.polls(), 1, "{name}");
        wire.find(&tmux(), cx);
        let script = wire.polls.borrow()[0].script.clone();
        let command = format!("kill-session -t {target}");
        assert!(script.contains(&command), "{script}");
        wire.say(&said("~R0\n", ""), cx);
        let shown = fixture.accessibility_tree(cx).replace("\\\"", "\"");
        assert!(shown.contains(&format!("The session \"{name}\" has ended.")));
    }
}

#[gpui_kit::test]
async fn without_a_connection_nothing_can_end(cx: &mut TestAppContext) {
    let (fixture, _, _server, _wire) = listed(&tmux(), cx).await;
    fixture.end_session("billing", cx);
    fixture.end_session("invoices, in use", cx);
    fixture.close_tab(0, cx);
    // The server was asked about the first one, and the second one waited.
    let shown = fixture.accessibility_tree(cx).replace("\\\"", "\"");
    assert!(shown.contains("\"billing\" was not ended: the server did not say"));
    assert!(shown.contains("\"invoices\" was not ended: no connection"));
    fixture.choose_in_menu("billing, disconnected", strings::END_SESSION, cx);
    assert!(!fixture.has_dialog(cx));
}

/// Much can change while the question is open.
#[gpui_kit::test]
async fn another_login_does_not_get_the_command(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = listed(&tmux(), cx).await;
    fixture.choose_in_menu("billing", strings::END_SESSION, cx);
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    let other = fixture.shell(id, cx);
    other.find(&tmux(), cx);
    fixture.choose("end-agree", cx);
    assert_eq!((wire.polls(), other.polls()), (0, 0));
    assert!(fixture.accessibility_tree(cx).contains("was not ended"));

    // The command is out already, and nobody hears its answer.
    let (fixture, id, _server, wire) = listed(&tmux(), cx).await;
    fixture.end_session("billing", cx);
    wire.find(&tmux(), cx);
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    assert!(fixture.accessibility_tree(cx).contains("It is not known"));
}
