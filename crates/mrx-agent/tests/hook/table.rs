//! The table and the script as text.

use mrx_agent::hook::{events, plugin, script};
use mrx_core::Agent;

use super::stand::{AGENTS, program};

/// The sum of the text belongs to the number: a server that has the script needs an update as
/// soon as one byte is not the same. A changed script takes the next number and a new sum.
#[test]
fn a_changed_script_has_another_revision() {
    for (text, revision, expected) in [
        (script::TEXT, script::REVISION, (1, SUM)),
        (plugin::TEXT, plugin::REVISION, (1, SUM_OF_PLUGIN)),
    ] {
        let sum = text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        assert_eq!((revision, sum), expected, "{sum:#x}");
        let first = text.lines().next().unwrap();
        assert!(first.contains(&format!("revision {revision}.")));
    }
}
const SUM: u64 = 0x5a16_1e0a_4d75_7f9f;
const SUM_OF_PLUGIN: u64 = 0xc9ae_38a0_09a4_6d6b;

#[test]
fn the_script_has_the_line_ends_of_a_server() {
    for text in [script::TEXT, plugin::TEXT] {
        assert!(text.is_ascii());
        assert!(!text.contains('\r'));
    }
}

/// Codex would ask a person again about a command that has changed.
#[test]
fn the_command_is_always_the_same() {
    assert_eq!(
        script::command(Agent::Claude, "stop"),
        r#"/bin/sh -c '(. "$0") 2>/dev/null; exit 0' "$HOME/.mremotex/agent-status.sh" claude stop"#
    );
}

/// The plugin has the parts of the command, because it starts no shell of its own around it.
#[test]
fn the_plugin_runs_the_same_command() {
    let text = plugin::TEXT;
    let body = text.split("COMMAND = '").nth(1).unwrap();
    let body = body.split_once("'\n").unwrap().0;
    let run = r#"spawn("/bin/sh", ["-c", COMMAND, script, "opencode", said]"#;
    let path = text.split("process.env.HOME + \"").nth(1).unwrap();
    let path = path.split_once('"').unwrap().0;
    assert!(text.contains(run));
    assert_eq!(
        format!("/bin/sh -c '{body}' \"$HOME{path}\" opencode stop"),
        script::command(Agent::OpenCode, "stop")
    );
}

#[test]
fn an_agent_accepts_the_entries() {
    // Claude asks a person about an event that it does not know. These versions were tried.
    let script = include_str!("../../../../scripts/check-agents.sh");
    let (_, tried) = script.split_once("\noldest)").unwrap();
    for agent in AGENTS {
        let events::Version {
            major,
            minor,
            patch,
        } = events::oldest(agent);
        let oldest = format!("{}={major}.{minor}.{patch}", program(agent));
        assert!(tried.split_whitespace().any(|it| it == oldest), "{oldest}");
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
