//! Prints the settings of every agent with our hooks next to a hook of somebody else, for
//! `scripts/check-agents.sh`.

use mrx_agent::hook::plugin;
use mrx_agent_setup::edit;
use mrx_core::Agent;
use serde_json::json;

/// The hook of the other one. Codex and Antigravity do not read comments, and nor does Claude.
const CLAUDE: &str = r#"{
  "hooks": {
    "Stop": [
      { "hooks": [{ "type": "command", "command": "echo ran >>~/other-claude" }] }
    ]
  }
}
"#;
const QWEN: &str = "{\r
	// The notes of a person.\r
	\"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo ran >>~/other-qwen\"}]}]}, /* and here */\r
	\"general\": {}\r
}";
const CODEX: &str =
    r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo ran >>~/other-codex"}]}]}}"#;
const ANTIGRAVITY: &str = r#"{
    "other": {
        "Stop": [
            {"type": "command", "command": "echo ran >>~/other-antigravity"}
        ]
    }
}
"#;

fn main() {
    let settings = |agent, old: &str| {
        let change = edit::plan(agent, Some(old.as_bytes())).unwrap();
        String::from_utf8(change.new.unwrap().to_vec()).unwrap()
    };
    let mut all = json!({
        ".claude/settings.json": settings(Agent::Claude, CLAUDE),
        ".qwen/settings.json": settings(Agent::Qwen, QWEN),
        ".codex/hooks.json": settings(Agent::Codex, CODEX),
        ".gemini/config/hooks.json": settings(Agent::Antigravity, ANTIGRAVITY),
    });
    all[format!(".config/opencode/{}", plugin::PATH)] = plugin::TEXT.into();
    println!("{all:#}");
}
