//! What the window says after a change. The files decide, not the answer.

use mrx_agent::hook::script;
use mrx_agent_setup::edit::Setup;
use mrx_core::{Agent, Command};

use super::agent_host::*;
use super::*;

const ALL: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];

async fn sent(host: &Host, cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let all = setting_up(host, cx).await;
    all.0.choose("setup-write", cx);
    assert!(is_change(&next_script(&all.3)));
    all
}

#[gpui_kit::test]
async fn each_agent_has_its_next_step(cx: &mut TestAppContext) {
    let host = Host::of(&ALL);
    let (fixture, _, _server, wire) = sent(&host, cx).await;
    let done = ["W0:DONE", "W1:DONE", "W2:DONE", "W3:DONE", "W4:DONE"];
    wire.say(&|n| Ok(written(n, &done)), cx);
    host.with_all().found(&wire, cx);
    let texts = fixture.texts(cx);
    for text in [
        "Claude is set up. It notices this by itself.",
        "OpenCode is set up. It notices this by itself.",
        "Qwen is set up. Restart it where it is running.",
        "Antigravity is set up. Restart it where it is running.",
        "Codex is set up. Restart it and confirm the hooks in its window.",
        "Claude: set up",
        strings::NOTHING_CHANGES,
    ] {
        assert!(texts.contains(text), "{text}\n\n{texts}");
    }
}

/// The answer got lost, but not what it was about.
#[gpui_kit::test]
async fn after_a_break_the_files_are_read_again(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude]);
    // None: the connection goes without a word.
    for error in [
        Some(ExecError::Lost),
        Some(ExecError::Timeout),
        Some(ExecError::TooLong),
        None,
    ] {
        let end = |wire: &Wire, cx: &mut TestAppContext| match error {
            Some(error) => wire.say(&|_| Err(error), cx),
            None => {
                wire.polls.borrow_mut().clear();
                cx.run_until_parked();
            }
        };
        let (fixture, _, _server, wire) = sent(&host, cx).await;
        end(&wire, cx);
        // Also if no agent names the folder any more.
        assert!(next_script(&wire).contains("'/home/ann/.claude'"));
        host.clone().with_all().found(&wire, cx);
        assert!(fixture.texts(cx).contains("Claude is set up."));

        // Nobody can look now.
        let (fixture, _, _server, wire) = sent(&host, cx).await;
        end(&wire, cx);
        wire.say(&|_| Err(ExecError::Lost), cx);
        assert!(fixture.texts(cx).contains(strings::END_UNKNOWN));
        assert!(!fixture.has("setup-write", cx));
        fixture.click("setup-look", cx);
        host.clone().with_all().found(&wire, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains("Claude is set up."));
        assert!(!texts.contains(strings::END_UNKNOWN));
    }
}

#[gpui_kit::test]
async fn a_change_that_never_ran_says_so(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude]);
    let (fixture, _, _server, wire) = sent(&host, cx).await;
    wire.say(&|_| Err(ExecError::NoChannel), cx);
    assert!(fixture.texts(cx).contains(strings::NOTHING_WRITTEN));
    assert_eq!(wire.polls(), 0);
    assert!(!fixture.is_set_up_off(cx), "it can be tried again");

    // What is on the screen is from another login.
    let (fixture, id, _server, _) = setting_up(&host, cx).await;
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    let wire = fixture.shell(id, cx);
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    fixture.choose("setup-write", cx);
    assert_eq!(wire.polls(), 0, "root would be set up");
    assert!(fixture.texts(cx).contains(strings::NOTHING_WRITTEN));
}

#[gpui_kit::test]
async fn a_deleted_server_leaves_the_end_open(cx: &mut TestAppContext) {
    let host = Host::of(&[Agent::Claude]);
    let (fixture, id, _server, _wire) = sent(&host, cx).await;
    fixture.run(Command::Remove { id }, cx);
    cx.run_until_parked();
    assert!(fixture.texts(cx).contains(strings::END_UNKNOWN));
}

#[gpui_kit::test]
async fn each_failure_has_its_words(cx: &mut TestAppContext) {
    let before = Host::of(&[Agent::Claude]);
    let mut other = before.clone();
    other.all[0].text = Some("{\"other\": 1}".into());
    let mut only_entries = before.clone().with_all();
    only_entries.script = None;
    let none: &[&str] = &[];
    for (lines, is_whole, after, words) in [
        (
            &["BUSY"][..],
            true,
            &before,
            "look what ~/.mremotex/lock is there",
        ),
        (&["W0:CHANGED"], true, &other, "the file is another one now"),
        (&["W0:FAILED"], true, &before, "could not write the file"),
        (
            none,
            false,
            &before,
            "the server did not say that it has ended",
        ),
        (
            &["W0:DONE"],
            true,
            &only_entries,
            "was not written. It has no status.",
        ),
        // The files win.
        (&["W0:DONE"], true, &before, "could not write the file"),
    ] {
        let (fixture, _, _server, wire) = sent(&before, cx).await;
        let answer = |n: &str| match is_whole {
            true => Ok(written(n, lines)),
            false => Ok(said(&format!("{n}BEGIN\n"))),
        };
        wire.say(&answer, cx);
        after.found(&wire, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(words), "{words}\n\n{texts}");
        assert!(!texts.contains("Claude is set up."), "{words}");
    }
}

/// The entries are right, so only the script goes out.
#[gpui_kit::test]
async fn a_missing_script_comes_back(cx: &mut TestAppContext) {
    let mut host = Host::of(&[Agent::Claude]).with_all();
    host.script = None;
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    let state = strings::setup_state(Agent::Claude, Setup::NeedsUpdate);
    assert!(fixture.texts(cx).contains(&state));
    assert_eq!(fixture.button_label("setup-write", cx), "Set up (1 file)");
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(script.contains("\nput_script ") && !script.contains("\nchange 0 "));
    wire.say(&|n| Ok(written(n, &[])), cx);
    host.with_all().found(&wire, cx);
    assert!(fixture.texts(cx).contains("Claude is set up."));

    // The only answer is about the other agent.
    let mut host = Host::of(&[Agent::Claude, Agent::Codex]);
    host.all[0].set_up();
    let (fixture, _, _server, wire) = sent(&host, cx).await;
    wire.say(&|n| Ok(written(n, &["W0:FAILED"])), cx);
    host.script = Some(script::TEXT.into());
    host.found(&wire, cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("Claude is set up.") && texts.contains("could not write the file"));
}
