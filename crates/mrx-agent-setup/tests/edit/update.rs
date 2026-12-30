//! Entries of an earlier version, and those that somebody has changed.

use mrx_agent::hook::{events, script};
use mrx_agent_setup::edit::{Setup, Warning, plan};
use mrx_core::Agent;

use super::{added, assert_ours, commands, removed, text};

#[test]
fn a_changed_entry_is_written_again() {
    let file = r#"{"hooks":{"Stop":[{"hooks":[{"command":"a"}]}]},"b":2}"#;
    for agent in [Agent::Claude, Agent::Codex, Agent::Qwen] {
        let with = added(agent, file);
        let stop = commands(agent, &with, "Stop")[1].clone();
        let stop = serde_json::to_string(&stop).unwrap();
        let right = format!("{stop}, \"timeout\": 5");
        let matcher = events::of(agent).iter().find_map(|event| event.matcher);
        let matcher = format!("\"matcher\": \"{}\", ", matcher.unwrap());
        for (from, to) in [
            (right.clone(), format!("{stop}, \"timeout\": 50")),
            (right.clone(), stop.clone()),
            (right.clone(), format!("{right}, \"async\": true")),
            (
                "\"matcher\": ".to_owned(),
                "\"matcher\": \"x\", \"_\": ".to_owned(),
            ),
            (matcher.clone(), String::new()),
            (matcher, "\"matcher\": null, ".to_owned()),
            (
                "\"type\": \"command\"".to_owned(),
                "\"type\": \"prompt\"".to_owned(),
            ),
            // Something of the group that we do not know.
            (
                "\"matcher\": ".to_owned(),
                "\"enabled\": false, \"matcher\": ".to_owned(),
            ),
            // An event that is not in the list any more, or not yet.
            ("\"PostToolUse\"".to_owned(), "\"PreCompact\"".to_owned()),
        ] {
            assert!(with.contains(&from), "{from} {with}");
            let old = with.replacen(&from, &to, 1);
            let change = plan(agent, Some(old.as_bytes())).unwrap();
            assert_eq!(change.state, Setup::NeedsUpdate, "{to}");
            assert!(!change.added.is_empty());
            let new = text(&change).unwrap();
            assert_ours(agent, new, 1);
            assert_eq!(removed(agent, new).as_deref(), Some(file), "{to}");
        }
    }
}

#[test]
fn an_entry_that_is_there_twice_stays_once() {
    let agent = Agent::Codex;
    let with = added(agent, "{}");
    let entry = with
        .lines()
        .find(|line| line.contains("codex stop"))
        .unwrap();
    let twice = with.replacen(entry, &format!("{entry},\n{entry}"), 1);
    let change = plan(agent, Some(twice.as_bytes())).unwrap();
    assert_eq!(change.state, Setup::NeedsUpdate);
    assert_eq!(text(&change), Some(with.as_str()));
    assert_eq!((change.added.len(), change.warnings), (0, vec![]));
}

/// What is right stays at its place: Codex would ask about it again.
#[test]
fn only_what_is_wrong_moves() {
    let agent = Agent::Codex;
    let ours = |word| script::command(agent, word);
    let hook = |command: &str, timeout: u8| {
        let command = serde_json::to_string(command).unwrap();
        format!(r#"{{"hooks":[{{"type":"command","command":{command},"timeout":{timeout}}}]}}"#)
    };
    let list = |first: String| [first, hook("a", 5)].join(",");
    let file = |timeout| {
        let stop = list(hook(&ours("stop"), timeout));
        let prompt = list(hook(&ours("prompt"), 5));
        format!(r#"{{"hooks":{{"Stop":[{stop}],"UserPromptSubmit":[{prompt}]}}}}"#)
    };
    let right = plan(agent, Some(file(5).as_bytes())).unwrap();
    assert_eq!(right.state, Setup::NeedsUpdate);
    assert_eq!(right.warnings, []);
    let new = text(&right).unwrap();
    assert_eq!(commands(agent, new, "Stop"), [&ours("stop"), "a"]);

    let wrong = plan(agent, Some(file(6).as_bytes())).unwrap();
    assert_eq!(wrong.warnings, [Warning::AsksAgain]);
    let new = text(&wrong).unwrap();
    assert_eq!(commands(agent, new, "Stop"), ["a", &ours("stop")]);
    let prompts = commands(agent, new, "UserPromptSubmit");
    assert_eq!(prompts, [&ours("prompt"), "a"]);
}
