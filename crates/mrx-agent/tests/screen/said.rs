//! The answer at the end of a turn.

use mrx_agent::said::said;
use mrx_core::Agent;

use super::sample;

const PARA: &str = "The build failed because the lock file is older than the manifest, so cargo \
     wanted to change it and the flag --locked did not let it do so. I have updated the lock file.\n\
     All 14 tests pass now.";
const SHORT: &str = "The build is green, all 14 tests pass.";
const TOOL: &str = "The folder has one file.";
const FAKE: &str = "I saw this in the log:\n● Done\n• Ran rm\n❯ 1. Yes\nNothing else.";
/// Its start has gone out of sight.
const HUGE: &str = "… Line 77 of the report. Line 78 of the report. Line 79 of the report.";

#[test]
fn the_last_answer_is_read() {
    let list = |sign| {
        format!(
            "Two things are left:\n{sign} rename the field\n{sign} run this:\n\
             cargo test --locked\nShall I go on?"
        )
    };
    let (dashes, points) = (list("-"), list("•"));
    for (name, expected) in [
        ("claude-2.1.358-said-short-130", Some(SHORT)),
        // A person has begun the next request.
        ("claude-2.1.358-said-typed-130", Some(SHORT)),
        ("claude-2.1.358-said-para-70", Some(PARA)),
        ("claude-2.1.358-said-tool-130", Some(TOOL)),
        ("claude-2.1.358-said-tool-70", Some(TOOL)),
        ("claude-2.1.358-said-list-130", Some(&*dashes)),
        ("claude-2.1.358-said-fake-130", Some(FAKE)),
        ("claude-2.1.358-said-huge-130", Some(HUGE)),
        // The one before it is not the answer.
        ("claude-2.1.358-said-empty-130", None),
        ("claude-2.1.335-said-para-70", Some(PARA)),
        ("claude-2.1.335-said-tool-130", Some(TOOL)),
        ("claude-2.1.335-said-huge-130", Some(HUGE)),
        ("claude-2.1.335-said-empty-130", None),
        ("codex-0.180.0-said-short-130", Some(SHORT)),
        ("codex-0.180.0-said-typed-130", Some(SHORT)),
        ("codex-0.180.0-said-para-70", Some(PARA)),
        // With a tip under it.
        ("codex-0.180.0-said-tool-70", Some(TOOL)),
        ("codex-0.180.0-said-tool-130", Some(TOOL)),
        ("codex-0.180.0-said-list-130", Some(&*points)),
        ("codex-0.180.0-said-fake-130", Some(FAKE)),
        ("codex-0.180.0-said-huge-130", Some(HUGE)),
        ("codex-0.180.0-said-empty-130", None),
        ("codex-0.165.0-said-para-70", Some(PARA)),
        ("codex-0.165.0-said-tool-130", Some(TOOL)),
        ("codex-0.165.0-said-huge-130", Some(HUGE)),
        ("codex-0.165.0-said-empty-130", None),
        // Nothing is over.
        ("claude-2.1.358-bash-130", None),
        ("claude-2.1.358-ask-130", None),
        ("codex-0.180.0-bash-130", None),
        ("codex-0.180.0-ask-130", None),
        // A command that is too long for its dialog.
        ("codex-0.180.0-big-130", None),
    ] {
        let (agent, screen) = sample(name);
        assert_eq!(said(agent, &screen).as_deref(), expected, "{name}");
    }
}

/// A turn can end with a tool and without a word after it.
#[test]
fn what_a_tool_does_is_no_answer() {
    for (name, last) in [
        ("claude-2.1.358-said-short-130", "● Bash(ls -la)"),
        (
            "claude-2.1.358-said-short-130",
            "● Write(a.txt)\n  ⎿  Wrote 2 lines",
        ),
        (
            "claude-2.1.358-said-short-130",
            "● Let me look.\n\n  Ran 2 shell commands",
        ),
        ("claude-2.1.358-said-short-130", "✻ Conversation compacted"),
        ("codex-0.180.0-said-short-130", "• Ran ls\n  └ a.txt"),
        ("codex-0.180.0-said-short-130", "▸ Ran ls"),
    ] {
        let (agent, screen) = sample(name);
        let sign = if agent == Agent::Claude { "●" } else { "•" };
        let other = screen.replace(&format!("{sign} {SHORT}"), last);
        assert_ne!(other, screen);
        assert_eq!(said(agent, &other), None, "{last}");
    }
    let (agent, screen) = sample("claude-2.1.358-said-short-130");
    let works = screen.replace("✻ ", "✶ ");
    assert_eq!(said(agent, &works), None, "it goes on");
}
