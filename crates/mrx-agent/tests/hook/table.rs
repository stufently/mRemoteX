//! The table and the script as text.

use mrx_agent::hook::{events, script};
use mrx_core::Agent;

use super::stand::AGENTS;

/// The sum of the text belongs to the number: a server that has the script needs an update as
/// soon as one byte is not the same. A changed script takes the next number and a new sum.
#[test]
fn a_changed_script_has_another_revision() {
    let sum = script::TEXT
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    assert_eq!((script::REVISION, sum), (1, SUM), "{sum:#x}");
    let first = script::TEXT.lines().next().unwrap();
    assert!(first.contains(&format!("revision {}.", script::REVISION)));
}
const SUM: u64 = 0x02e9_78cb_f18f_8012;

#[test]
fn the_script_has_the_line_ends_of_a_server() {
    assert!(script::TEXT.is_ascii());
    assert!(!script::TEXT.contains('\r'));
}

/// Codex would ask a person again about a command that has changed.
#[test]
fn the_command_is_always_the_same() {
    assert_eq!(
        script::command(Agent::Claude, "stop"),
        r#"/bin/sh -c '(. "$0") 2>/dev/null; exit 0' "$HOME/.mremotex/agent-status.sh" claude stop"#
    );
}

#[test]
fn an_agent_accepts_the_entries() {
    for agent in AGENTS {
        for event in events::of(agent) {
            // Another character makes a regular expression of it, which is also true of a part.
            let is_plain = |c: char| c.is_ascii_lowercase() || c == '_' || c == '|';
            assert!(event.matcher.is_none_or(|text| text.chars().all(is_plain)));
            let limit = match (agent, event.name) {
                (Agent::Codex, "Interrupt" | "SessionEnd") => 3,
                _ => 5,
            };
            assert_eq!(event.timeout, limit, "{agent:?} {event:?}");
        }
    }
}
