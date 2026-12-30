//! Prints the files with our hooks for every agent, for `scripts/check-agents.sh`.

use mrx_agent::hook::events::{self, HookEvent};
use mrx_agent::hook::{plugin, script};
use mrx_core::Agent;
use serde_json::{Map, Value, json};

fn main() {
    let claude = json!({"hooks": groups(Agent::Claude)});
    let qwen = json!({"hooks": groups(Agent::Qwen)});
    let codex = json!({"hooks": groups(Agent::Codex)});
    let antigravity = json!({"mremotex": groups(Agent::Antigravity)});
    let mut all = json!({
        ".claude/settings.json": claude,
        ".qwen/settings.json": qwen,
        ".codex/hooks.json": codex,
        ".gemini/config/hooks.json": antigravity,
    });
    all[format!(".config/opencode/{}", plugin::PATH)] = plugin::TEXT.into();
    println!("{all:#}");
}

/// The list of each event. Antigravity has groups only for tools.
fn groups(agent: Agent) -> Map<String, Value> {
    let mut events = Map::new();
    for event in events::of(agent) {
        let hook = hook(agent, event);
        let entry = match event.matcher {
            Some(matcher) => json!({"matcher": matcher, "hooks": [hook]}),
            None if agent == Agent::Antigravity => hook,
            None => json!({"hooks": [hook]}),
        };
        let list = events.entry(event.name).or_insert_with(|| json!([]));
        list.as_array_mut().unwrap().push(entry);
    }
    events
}

fn hook(agent: Agent, event: &HookEvent) -> Value {
    let command = script::command(agent, event.word);
    json!({"type": "command", "command": command, "timeout": event.timeout})
}
