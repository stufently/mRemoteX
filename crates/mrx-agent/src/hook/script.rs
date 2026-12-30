//! The script that all hooks run, and the command that runs it.

use mrx_core::Agent;

use super::value::name;

/// What `~/.mremotex/agent-status.sh` has to be. It is also in its first line.
pub const REVISION: u32 = 1;
pub const TEXT: &str = include_str!("agent-status.sh");

/// The command of a hook, for any shell. It never changes: Codex asks a person again about a
/// command that is not the same. Without the script it does nothing.
pub fn command(agent: Agent, word: &str) -> String {
    let agent = name(agent);
    format!(
        "/bin/sh -c '[ ! -r \"$0\" ] || . \"$0\"' \"$HOME/.mremotex/agent-status.sh\" {agent} {word}"
    )
}
