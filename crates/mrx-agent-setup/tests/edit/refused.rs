//! Where the form of a file leaves a doubt, nothing is changed.

use mrx_agent::hook::plugin;
use mrx_agent_setup::edit::{MAX_FILE, Refused, Setup, plan, remove};
use mrx_core::Agent;

use super::{AGENTS, holder};

const LISTS: [&str; 8] = [
    "{}",
    "null",
    r#""x""#,
    "[1]",
    "[[]]",
    "[null]",
    r#"[{"hooks":1}]"#,
    r#"[{"hooks":[1]}]"#,
];

#[test]
fn a_file_that_is_not_understood_stays() {
    let deep = "[".repeat(600) + &"]".repeat(600);
    let deep = format!(r#"{{"a":{deep}}}"#);
    let mut table = vec![
        (deep.as_str(), Refused::NotJson),
        ("{", Refused::NotJson),
        ("{} {}", Refused::NotJson),
        ("{'a': 1}", Refused::NotJson),
        ("{a: 1}", Refused::NotJson),
        (r#"{"a": 1,}"#, Refused::NotJson),
        (r#"{"a": 1 "b": 2}"#, Refused::NotJson),
        (r#"{"a": 01}"#, Refused::NotJson),
        (r#"{"a": +1}"#, Refused::NotJson),
        (r#"{"a": NaN}"#, Refused::NotJson),
        (r#"{"a": "\z"}"#, Refused::NotJson),
        ("{\"a\": \"\n\"}", Refused::NotJson),
        ("{\"a\":\u{a0}1}", Refused::NotJson),
        ("\u{a0}", Refused::NotJson),
        ("\0", Refused::NotJson),
        ("\u{feff}\u{feff}{}", Refused::NotJson),
        ("[]", Refused::UnknownShape),
        ("null", Refused::UnknownShape),
        (r#""K""#, Refused::UnknownShape),
        (r#"{"K":[]}"#, Refused::UnknownShape),
        (r#"{"K":null}"#, Refused::UnknownShape),
        // Twice the same name, also in other letters.
        (r#"{"K":{},"a":1,"K":{}}"#, Refused::UnknownShape),
        (r#"{"K":{"Stop":[],"\u0053top":[]}}"#, Refused::UnknownShape),
        (
            r#"{"K":{"Stop":[{"hooks":[],"hooks":[]}]}}"#,
            Refused::UnknownShape,
        ),
    ];
    let lists = LISTS.map(|list| format!(r#"{{"K":{{"Stop":{list}}}}}"#));
    table.extend(
        lists
            .iter()
            .map(|file| (file.as_str(), Refused::UnknownShape)),
    );
    for agent in AGENTS {
        for (file, refused) in &table {
            let file = file.replace('K', holder(agent));
            let result = plan(agent, Some(file.as_bytes())).unwrap_err();
            assert_eq!(result, *refused, "{agent:?} {file}");
            let result = remove(agent, Some(file.as_bytes())).unwrap_err();
            assert_eq!(result, *refused, "{agent:?} {file}");
        }
        let result = plan(agent, Some(b"{\"a\": \"\xff\"}")).unwrap_err();
        assert_eq!(result, Refused::NotJson);
    }
}

/// A shell cannot keep it, not even in a comment.
#[test]
fn a_file_with_a_nul_stays() {
    let result = plan(Agent::Qwen, Some(b"{/*\0*/}")).unwrap_err();
    assert_eq!(result, Refused::NotJson);
}

#[test]
fn only_qwen_reads_comments() {
    for agent in AGENTS {
        for file in ["// a\n{}", "{} /* a */", "{\"a\": 1 // b\n}"] {
            let result = plan(agent, Some(file.as_bytes())).map(|change| change.state);
            let expected = match agent {
                Agent::Qwen => Ok(Setup::NotSetUp),
                _ => Err(Refused::Comments),
            };
            assert_eq!(result, expected, "{agent:?} {file}");
        }
        let broken = plan(agent, Some(b"// a\n{")).unwrap_err();
        assert_eq!(broken, Refused::NotJson);
    }
    // Our text would be a part of the comment.
    let only = plan(Agent::Qwen, Some(b"// a")).unwrap_err();
    assert_eq!(only, Refused::UnknownShape);
}

/// Qwen has lists of names there, and nobody knows what comes next.
#[test]
fn what_is_not_an_event_of_ours_can_have_any_form() {
    let file = r#"{"hooks":{"disabled":["x"],"enabled":true,"Next":[1,{"hooks":2}]}}"#;
    for agent in [Agent::Claude, Agent::Codex, Agent::Qwen] {
        let change = plan(agent, Some(file.as_bytes())).unwrap();
        let with = super::text(&change).unwrap();
        assert_eq!(super::removed(agent, with).as_deref(), Some(file));
    }
}

#[test]
fn a_long_file_is_too_long() {
    let file = |length: usize| format!("{{\"a\":\"{}\"}}", "x".repeat(length - 8));
    for agent in AGENTS {
        let long = plan(agent, Some(file(MAX_FILE + 1).as_bytes())).unwrap_err();
        assert_eq!(long, Refused::TooLarge);
        // It would be too long with our entries, and nobody could take them out again.
        let full = plan(agent, Some(file(MAX_FILE).as_bytes())).unwrap_err();
        assert_eq!(full, Refused::TooLarge);
        assert!(plan(agent, Some(file(MAX_FILE - 9000).as_bytes())).is_ok());
    }
}

#[test]
fn the_file_of_opencode_is_ours_or_nobody_touches_it() {
    let agent = Agent::OpenCode;
    let ours = plugin::TEXT;
    let revision = |number: u32| format!("revision {number}");
    let (this, next) = (plugin::REVISION, plugin::REVISION + 1);
    let newer = ours.replacen(&revision(this), &revision(next), 1);
    let changed = format!("{ours}// more\n");
    for (old, state, new) in [
        (None, Setup::NotSetUp, ours),
        (Some(ours), Setup::SetUp, ours),
        (Some(changed.as_str()), Setup::NeedsUpdate, ours),
        // Of another computer with a newer program.
        (Some(newer.as_str()), Setup::SetUp, newer.as_str()),
    ] {
        let change = plan(agent, old.map(str::as_bytes)).unwrap();
        assert_eq!((change.state, super::text(&change)), (state, Some(new)));
        assert_eq!(change.added.is_empty(), state == Setup::SetUp);
        let change = remove(agent, old.map(str::as_bytes)).unwrap();
        assert_eq!((change.state, super::text(&change)), (state, None));
    }
    for other in [
        "",
        "export default {}\n",
        "// mRemoteX, revision x.",
        "// mRemoteX, revision 1",
        "\n// mRemoteX, revision 1.",
    ] {
        for result in [
            plan(agent, Some(other.as_bytes())),
            remove(agent, Some(other.as_bytes())),
        ] {
            assert_eq!(result.unwrap_err(), Refused::UnknownShape, "{other}");
        }
    }
}
