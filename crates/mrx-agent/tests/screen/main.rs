//! What a person could read on the screen of an agent. The samples in `samples` are what tmux gives of
//! the real programs that `scripts/check-agents.sh` starts: the agent, its version, what it shows and
//! the width.

mod dialogs;
mod said;

use std::fs;

use mrx_core::Agent;

fn sample(name: &str) -> (Agent, String) {
    let agent = match name.split('-').next() {
        Some("claude") => Agent::Claude,
        Some("codex") => Agent::Codex,
        Some("qwen") => Agent::Qwen,
        _ => panic!("{name}"),
    };
    let file = format!("tests/screen/samples/{name}.txt");
    (agent, fs::read_to_string(file).unwrap())
}
