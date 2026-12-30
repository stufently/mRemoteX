//! The option that a hook sets on its pane.

use mrx_agent::hook::value::{Value, parse};
use mrx_agent::{Raw, Reason, Source, Stamp, Status};
use mrx_core::Agent;

const STAMP: &str = "1798300123000000000";

#[test]
fn every_state_of_every_agent_is_read() {
    let permission = Status::NeedsInput(Some(Reason::Permission));
    let question = Status::NeedsInput(Some(Reason::Question));
    let unnamed = Status::NeedsInput(None);
    for (text, agent, status, maybe) in [
        ("claude:idle:none", Agent::Claude, Status::Idle, false),
        ("codex:working:none", Agent::Codex, Status::Working, false),
        (
            "qwen:working:background",
            Agent::Qwen,
            Status::Working,
            false,
        ),
        (
            "antigravity:done:none",
            Agent::Antigravity,
            Status::Done,
            false,
        ),
        ("qwen:error:none", Agent::Qwen, Status::Error, false),
        ("opencode:done:none", Agent::OpenCode, Status::Done, false),
        (
            "claude:blocked:permission",
            Agent::Claude,
            permission,
            false,
        ),
        ("claude:blocked:question", Agent::Claude, question, false),
        ("claude:blocked:none", Agent::Claude, unnamed, false),
        ("codex:blocked:maybe", Agent::Codex, unnamed, true),
    ] {
        let expected = Value {
            agent,
            raw: Some(Raw {
                source: Source::Hook,
                status,
                maybe,
                stamp: Stamp::new(STAMP),
                message: None,
            }),
            pid: 4711,
            start: 665_626_346,
        };
        let value = parse(&format!("1:{STAMP}:{text}:4711:665626346"));
        assert_eq!(value, Some(expected), "{text}");
    }
    let gone = parse(&format!("1:{STAMP}:claude:gone:none:4711:99")).unwrap();
    assert_eq!((gone.agent, gone.raw), (Agent::Claude, None));
}

#[test]
fn what_no_hook_has_written_is_no_value() {
    let good = format!("1:{STAMP}:claude:idle:none:4711:99");
    assert!(parse(&good).is_some());
    for (from, to) in [
        ("1:1798", "2:1798"),
        (STAMP, "1798300123"),
        ("claude", "Claude"),
        ("claude", "gemini"),
        ("idle", "asleep"),
        ("none", "auth"),
        // A reason belongs to a question.
        ("none", "permission"),
        ("4711", "+4711"),
        ("4711", ""),
        ("4711", "99999999999"),
        (":99", ":-99"),
        (":99", ""),
        (":99", ":99:"),
        (":99", ":99\n"),
    ] {
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good);
        assert_eq!(parse(&bad), None, "{bad:?}");
    }
    assert_eq!(parse(""), None);
}
