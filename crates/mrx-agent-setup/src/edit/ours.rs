//! Which hooks are ours.

use jsonc_parser::ast::{Object, Value};
use mrx_agent::hook::events::HookEvent;
use mrx_agent::hook::script;
use mrx_core::Agent;

/// Whether the hook runs our script. Only the very command counts: another one can have the name
/// of the script in it and still be somebody's own.
pub(super) fn is_ours(agent: Agent, hook: &Object) -> bool {
    let command = hook.get_string("command").map(|command| &command.value);
    let word = command.and_then(|command| {
        let start = script::command(agent, "");
        command.strip_prefix(start.as_str())
    });
    word.is_some_and(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_lowercase()))
}

/// Whether the hook is the one that this version writes.
pub(super) fn is_exact(agent: Agent, hook: &Object, event: &HookEvent) -> bool {
    let text = |name| hook.get_string(name).map(|value| value.value.as_ref());
    let timeout = hook.get_number("timeout").map(|timeout| timeout.value);
    hook.properties.len() == 3
        && text("type") == Some("command")
        && text("command") == Some(script::command(agent, event.word).as_str())
        && timeout == Some(event.timeout.to_string().as_str())
}

/// Whether the group with the hook has the matcher of the event, and nothing that we do not know.
pub(super) fn has_matcher(group: &Object, event: &HookEvent) -> bool {
    let known = |name: &str| matches!(name, "matcher" | "hooks");
    group
        .properties
        .iter()
        .all(|prop| known(prop.name.as_str()))
        && match group.get("matcher").map(|matcher| &matcher.value) {
            None => event.matcher.is_none(),
            Some(Value::StringLit(matcher)) => matcher.value == event.matcher.unwrap_or_default(),
            Some(_) => false,
        }
}

/// The hook as it comes into the file, with its group if the event has groups.
pub(super) fn text(agent: Agent, event: &HookEvent) -> String {
    let command = script::command(agent, event.word);
    let command = command.replace('\\', r"\\").replace('"', "\\\"");
    let timeout = event.timeout;
    let hook = format!(r#"{{ "type": "command", "command": "{command}", "timeout": {timeout} }}"#);
    match event.matcher {
        Some(matcher) => format!(r#"{{ "matcher": "{matcher}", "hooks": [{hook}] }}"#),
        None if agent == Agent::Antigravity => hook,
        None => format!(r#"{{ "hooks": [{hook}] }}"#),
    }
}
