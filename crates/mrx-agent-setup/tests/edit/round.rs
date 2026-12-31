//! Our entries come and go, and the file is as it was.

use mrx_agent_setup::edit::{Setup, plan, remove};
use mrx_core::Agent;

use super::{AGENTS, added, assert_ours, holder, removed, text};

/// Files with "K" for the property of the events, and how many hooks of others they have.
const FILES: &[(&str, usize)] = &[
    ("", 0),
    ("\n", 0),
    (" \r\n\t", 0),
    ("{}", 0),
    ("{}\n", 0),
    ("{ }", 0),
    ("{\n}\n", 0),
    ("\n{\r\n}\r\n\r\n", 0),
    ("\u{feff}", 0),
    ("\u{feff}{}\r\n", 0),
    ("\u{feff}{\r\n\t\"a\": 1\r\n}", 0),
    (r#"{"a":1}"#, 0),
    (r#"{"a": {"K": 1}, "b": ["}", "]"] }"#, 0),
    (r#"{"K":{}}"#, 0),
    (r#"{"K": { }, "a": 1}"#, 0),
    ("{\n  \"K\": {\n  }\n}\n", 0),
    (r#"{"K":{"Stop":[]}}"#, 0),
    (r#"{"K":{"Stop":[ ],"PreToolUse":[]},"a":1}"#, 0),
    (
        "{\n    \"a\": \"\\n\\\"\",\n    \"K\": {\n        \"Stop\": [\n        ]\n    }\n}",
        0,
    ),
    (
        r#"{"\u0061":1,"K":{"Stop":[{"hooks":[{"type":"command","command":"x"}]}]}}"#,
        1,
    ),
    (
        "{\n\t\"K\": {\n\t\t\"Stop\": [\n\t\t\t{ \"hooks\": [{ \"command\": \"a\" }, { \"command\": \"b\" }] }\n\t\t],\n\
         \t\t\"Other\": [{ \"hooks\": [{ \"command\": \"c\" }] }]\n\t},\n\t\"z\": null\n}\n",
        3,
    ),
    (
        "{\r\n  \"K\": {\r\n    \"Stop\": [\r\n      {\r\n        \"matcher\": \"\",\r\n        \"hooks\": [\r\n\
         {\"command\": \"a\"}\r\n        ]\r\n      }\r\n    ],\r\n    \"SessionStart\": []\r\n  }\r\n}\r\n",
        1,
    ),
];

#[test]
fn a_file_is_the_same_again_after_our_entries() {
    for agent in AGENTS {
        for (file, others) in FILES {
            let file = file.replace('K', holder(agent));
            let with = added(agent, &file);
            assert_ours(agent, &with, *others);
            assert_eq!(
                removed(agent, &with),
                Some(file.clone()),
                "{agent:?} {with}"
            );

            let again = plan(agent, Some(with.as_bytes())).unwrap();
            assert_eq!(text(&again), Some(with.as_str()));
            assert_eq!((again.state, again.added.len()), (Setup::SetUp, 0));
            // Nothing of ours, nothing to do.
            assert_eq!(removed(agent, &file), Some(file));
        }
    }
}

#[test]
fn a_new_file_goes_away_again() {
    for agent in AGENTS {
        let new = plan(agent, None).unwrap();
        assert_eq!(new.state, Setup::NotSetUp);
        let new = text(&new).unwrap();
        assert_ours(agent, new, 0);
        assert!(new.ends_with("}\n") && !new.ends_with("\n\n"));
        assert_eq!(removed(agent, new), None);
        let nothing = remove(agent, None).unwrap();
        assert_eq!((text(&nothing), nothing.state), (None, Setup::NotSetUp));
    }
}

/// Only white space is no JSON, and Codex complains about it at each start.
#[test]
fn a_new_file_goes_away_also_with_white_space_of_a_person() {
    for agent in AGENTS {
        let new = plan(agent, None).unwrap();
        let new = text(&new).unwrap();
        for (before, after) in [
            ("", "\n"),
            ("", "\n\n"),
            ("", "\r\n"),
            ("", " "),
            ("", "\t\n"),
            ("\n", ""),
            ("\n", "\n"),
        ] {
            let file = format!("{before}{new}{after}");
            assert_eq!(
                removed(agent, &file),
                None,
                "{agent:?} {before:?} {after:?}"
            );
        }
    }
}

/// Everything else in the file is in the same order around our lines, and the lines look like
/// those of the file.
#[test]
fn our_lines_look_like_the_others() {
    let file = "{\r\n\t\"model\": \"x\"\r\n}";
    let with = added(Agent::Codex, file);
    let start = "{\r\n\t\"model\": \"x\",\r\n\t\"hooks\": {\r\n\t\t\"UserPromptSubmit\": [\r\n\t\t\t{ \"hooks\"";
    assert!(with.starts_with(start), "{with}");
    assert!(with.ends_with("] }\r\n\t\t]\r\n\t}\r\n}"), "{with}");
    assert_eq!(with.matches('\n').count(), with.matches("\r\n").count());
}

/// Agents write their settings anew, in their own form.
#[test]
fn a_file_that_the_agent_has_written_anew_is_understood() {
    for agent in AGENTS {
        let file = r#"{"a":1,"K":{"Stop":[{"hooks":[{"command":"x"}]}]}}"#;
        let file = file.replace('K', holder(agent));
        for pretty in [true, false] {
            let with = super::json(&added(agent, &file));
            let with = if pretty {
                serde_json::to_string_pretty(&with).unwrap()
            } else {
                with.to_string()
            };
            let state = plan(agent, Some(with.as_bytes())).unwrap().state;
            assert_eq!(state, Setup::SetUp, "{with}");
            let without = removed(agent, &with).unwrap();
            // In one line our own lists look like empty ones of somebody else.
            if pretty {
                assert_eq!(super::json(&without), super::json(&file), "{without}");
            }
            let state = plan(agent, Some(without.as_bytes())).unwrap().state;
            assert_eq!(state, Setup::NotSetUp);
        }
    }
}
