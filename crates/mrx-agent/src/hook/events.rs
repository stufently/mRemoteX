//! Which events of an agent run the script, and which word tells it what has happened.

use mrx_core::Agent;

/// An entry in the settings of an agent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HookEvent {
    pub name: &'static str,
    /// Plain names with `|` between them. All agents compare such a matcher with the whole value.
    pub matcher: Option<&'static str>,
    /// The second argument of the script. It is a part of the command that a person trusts in
    /// Codex, so it stays as it is. What it means can change in the script.
    pub word: &'static str,
    /// Seconds. Codex allows no more than 3 for some events.
    pub timeout: u8,
}

/// Of an agent, as `--version` prints it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

const fn all(name: &'static str, word: &'static str) -> HookEvent {
    HookEvent {
        name,
        matcher: None,
        word,
        timeout: 5,
    }
}

const fn only(name: &'static str, matcher: &'static str, word: &'static str) -> HookEvent {
    HookEvent {
        matcher: Some(matcher),
        ..all(name, word)
    }
}

const fn short(name: &'static str, word: &'static str) -> HookEvent {
    HookEvent {
        timeout: 3,
        ..all(name, word)
    }
}

/// An unknown event makes Claude ask a question at each start, see `oldest`. After a compaction
/// in the middle of a turn the session starts, too, so that source is left out.
const CLAUDE: &[HookEvent] = &[
    only("SessionStart", "startup|resume|clear|fork", "start"),
    all("UserPromptSubmit", "prompt"),
    all("PostToolUse", "tool"),
    all("PostToolUseFailure", "tool"),
    all("PermissionRequest", "permission"),
    only("Notification", "permission_prompt", "asks"),
    only(
        "Notification",
        "elicitation_dialog|elicitation_url_dialog|agent_needs_input",
        "question",
    ),
    all("Interrupt", "interrupt"),
    all("Stop", "stop"),
    all("StopFailure", "fail"),
    all("SessionEnd", "end"),
];

/// No `PermissionRequest`: it also comes when nobody is asked. After a turn that a person has
/// stopped there is only `idle_prompt`.
const QWEN: &[HookEvent] = &[
    only("SessionStart", "startup|resume|clear|branch", "start"),
    all("UserPromptSubmit", "prompt"),
    all("PostToolUse", "tool"),
    all("PostToolUseFailure", "tool"),
    only("Notification", "permission_prompt", "asks"),
    only("Notification", "idle_prompt", "waiting"),
    all("Stop", "stop"),
    all("StopFailure", "fail"),
    all("SessionEnd", "end"),
];

/// `PermissionRequest` is the same when Codex itself decides. After an error of the server there is
/// no `Stop`.
const CODEX: &[HookEvent] = &[
    all("UserPromptSubmit", "prompt"),
    all("PreModelRequest", "model"),
    all("PostModelRequest", "response"),
    only("PreToolUse", "request_user_input", "question"),
    all("PostToolUse", "tool"),
    all("PermissionRequest", "maybe"),
    all("PostCompact", "compact"),
    short("Interrupt", "interrupt"),
    all("Stop", "stop"),
    short("SessionEnd", "end"),
];

/// It has no event for its end and none for a usual question about a permission.
const ANTIGRAVITY: &[HookEvent] = &[
    all("SessionStart", "start"),
    all("PreInvocation", "model"),
    only("PreToolUse", "ask_question", "question"),
    only("PostToolUse", "ask_question", "tool"),
    all("Stop", "stop"),
];

/// Of OpenCode: none, see `plugin`.
pub fn of(agent: Agent) -> &'static [HookEvent] {
    match agent {
        Agent::Claude => CLAUDE,
        Agent::Codex => CODEX,
        Agent::Antigravity => ANTIGRAVITY,
        Agent::Qwen => QWEN,
        Agent::OpenCode => &[],
    }
}

/// The first version with all that we need. Nothing is set up for an older one.
pub fn oldest(agent: Agent) -> Version {
    let (major, minor, patch) = match agent {
        Agent::Claude => (2, 1, 335),
        Agent::Codex => (0, 165, 0),
        Agent::Antigravity => (1, 5, 30),
        Agent::Qwen => (0, 26, 9),
        // The first one that tells a plugin of the jobs in the background.
        Agent::OpenCode => (2, 4, 0),
    };
    Version {
        major,
        minor,
        patch,
    }
}
