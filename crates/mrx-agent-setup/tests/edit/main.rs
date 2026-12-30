//! What becomes of the settings of an agent, byte by byte.

mod leaks;
mod others;
mod refused;
mod round;
mod update;
mod version;

use mrx_agent::hook::events;
use mrx_agent_setup::edit::{Change, plan, remove};
use mrx_core::Agent;
use serde_json::Value;

/// They have their hooks in JSON.
const AGENTS: [Agent; 4] = [Agent::Claude, Agent::Codex, Agent::Antigravity, Agent::Qwen];

/// The property with the events.
fn holder(agent: Agent) -> &'static str {
    match agent {
        Agent::Antigravity => "mremotex",
        _ => "hooks",
    }
}

fn text(change: &Change) -> Option<&str> {
    let new = change.new.as_ref()?;
    Some(std::str::from_utf8(new).unwrap())
}

fn added(agent: Agent, old: &str) -> String {
    let change = plan(agent, Some(old.as_bytes())).unwrap();
    text(&change).unwrap().to_owned()
}

fn removed(agent: Agent, old: &str) -> Option<String> {
    let change = remove(agent, Some(old.as_bytes())).unwrap();
    text(&change).map(str::to_owned)
}

fn json(text: &str) -> Value {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

/// The command of each hook in the list of an event.
fn commands(agent: Agent, text: &str, event: &str) -> Vec<String> {
    let json = json(text);
    let Some(list) = json[holder(agent)][event].as_array() else {
        return Vec::new();
    };
    let hooks = list.iter().flat_map(|item| match item["hooks"].as_array() {
        Some(hooks) => hooks.clone(),
        None => vec![item.clone()],
    });
    let commands = hooks.map(|hook| hook["command"].as_str().unwrap().to_owned());
    commands.collect()
}

/// Checks that the text has exactly our entries besides `others` commands of somebody else.
fn assert_ours(agent: Agent, text: &str, others: usize) {
    let json = json(text);
    let lists = json[holder(agent)].as_object().unwrap();
    let mut found = 0;
    for name in lists.keys() {
        found += commands(agent, text, name).len();
    }
    assert_eq!(found, events::of(agent).len() + others, "{agent:?} {text}");
    for event in events::of(agent) {
        let command = mrx_agent::hook::script::command(agent, event.word);
        let list = json[holder(agent)][event.name].as_array().unwrap();
        let is_there = list.iter().any(|item| {
            let hook = item["hooks"].get(0).unwrap_or(item);
            hook["command"] == command.as_str()
                && hook["type"] == "command"
                && hook["timeout"] == event.timeout
                && item["matcher"].as_str() == event.matcher
        });
        assert!(is_there, "{agent:?} {} {text}", event.name);
    }
}
