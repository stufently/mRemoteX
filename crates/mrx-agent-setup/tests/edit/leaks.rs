//! The settings of an agent can have keys in them.

use mrx_agent_setup::edit::{plan, remove};
use mrx_core::Agent;

use super::AGENTS;

const KEY: &str = "hunter2-Щука";
const FILES: [&str; 6] = [
    r#"{"env":{"KEY":"KEY"},"hooks":{"Stop":[{"hooks":[{"command":"x KEY"}]}]}}"#,
    r#"{"env":"KEY" 1}"#,
    r#"{"env":"KEY\x"}"#,
    r#"{"hooks":"KEY","mremotex":"KEY"}"#,
    "// KEY\n{}",
    "KEY",
];

#[test]
fn a_key_is_only_in_the_file() {
    for agent in AGENTS.into_iter().chain([Agent::OpenCode]) {
        for file in FILES {
            let file = file.replace("KEY", KEY);
            let old = Some(file.as_bytes());
            for result in [plan(agent, old), remove(agent, old)] {
                let shown = format!("{result:?}");
                assert!(
                    !shown.contains("hunter2") && !shown.contains("env"),
                    "{shown}"
                );
                let Ok(change) = result else { continue };
                assert!(change.added.iter().all(|line| !line.contains("hunter2")));
                assert!(super::text(&change).unwrap().contains(KEY));
            }
        }
    }
}

/// The lines for the screen are all that comes into the file.
#[test]
fn the_shown_lines_are_the_new_ones() {
    let file = format!("{{\n  \"key\": \"{KEY}\"\n}}\n");
    for agent in AGENTS {
        let change = plan(agent, Some(file.as_bytes())).unwrap();
        let new = super::text(&change).unwrap();
        let mut left: Vec<_> = new.lines().collect();
        for line in &change.added {
            let place = left.iter().position(|other| other == line);
            left.remove(place.unwrap_or_else(|| panic!("{line}")));
        }
        assert_eq!(left, ["{", &format!("  \"key\": \"{KEY}\","), "}"]);
    }
}
