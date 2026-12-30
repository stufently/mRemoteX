//! What real agents have sent, with an API that was made up. Only the sequences for the terminal are
//! left, in their order.

mod opencode;

use mrx_agent::Reason::{self, Auth, Permission, Question};
use mrx_agent::Status::{self, Done, Error, Idle, NeedsInput, Working};
use mrx_agent::program::Records;
use mrx_core::Agent;

use super::programs::terminal;
use super::*;

const fn asks(reason: Reason) -> Option<Status> {
    Some(NeedsInput(Some(reason)))
}

const TRUST: Option<Status> = asks(Permission);
const APPROVAL: Option<Status> = asks(Permission);

/// Each output with the status after it. None: no agent. The message is there if it was sent.
fn play(agent: Agent, steps: &[(&str, Option<Status>)]) {
    // As whole texts and byte by byte.
    for size in [usize::MAX, 1] {
        let mut t = terminal(Programs::Answer);
        let mut records = Records::default();
        for (index, (output, expected)) in steps.iter().enumerate() {
            for chunk in output.as_bytes().chunks(size) {
                t.feed(chunk);
                for event in t.take_programs() {
                    records.apply(event);
                }
            }
            let step = format!("{agent:?}, step {index}");
            let raw = records.raw();
            assert_eq!(raw.as_ref().map(|(_, raw)| raw.status), *expected, "{step}");
            if let Some((found, raw)) = raw {
                assert_eq!(found, agent, "{step}");
                assert_eq!(raw.message.is_some(), output.contains("msg="), "{step}");
            }
        }
        assert_eq!(t.screen().line_text(0), "");
    }
}

/// Claude Code 2.1.358. It sends nothing without an answer.
#[test]
fn claude_code() {
    play(
        Agent::Claude,
        &[
            (
                "\x1b]7501;?\x07\x1b[c\x1b]7501;state=blocked:app=claude-code:kind=permission:msg=dHJ1c3QgdGhpcyBmb2xkZXI=\x07",
                TRUST,
            ),
            ("\x1b]7501;state=clear\x07", None),
            ("\x1b]7501;state=idle:app=claude-code\x07\x1b[c", Some(Idle)),
            ("\x1b]7501;state=working:app=claude-code\x07", Some(Working)),
            ("\x1b]7501;state=done:app=claude-code\x07", Some(Done)),
            // A command, and somebody allows it.
            ("\x1b]7501;state=working:app=claude-code\x07", Some(Working)),
            (
                "\x1b]7501;state=blocked:app=claude-code:kind=permission:msg=YXBwcm92ZSBCYXNoOiB0b3VjaCAvaC93L21hZGU=\x07",
                APPROVAL,
            ),
            ("\x1b]7501;state=working:app=claude-code\x07", Some(Working)),
            ("\x1b]7501;state=done:app=claude-code\x07", Some(Done)),
            // A question, and Esc.
            ("\x1b]7501;state=working:app=claude-code\x07", Some(Working)),
            (
                "\x1b]7501;state=blocked:app=claude-code:kind=question:msg=YW5zd2VyOiBXaGljaCBjb2xvcj8gKFJlZCDCtyBCbHVlKQ==\x07",
                asks(Question),
            ),
            ("\x1b]7501;state=idle:app=claude-code\x07", Some(Idle)),
            // An error of the API, then /clear and /exit.
            ("\x1b]7501;state=working:app=claude-code\x07", Some(Working)),
            (
                "\x1b]7501;state=error:app=claude-code:msg=QVBJIEVycm9yOiA0MDAgc3R1YiBlcnJvciA0MDA=\x07",
                Some(Error),
            ),
            ("\x1b]7501;state=idle:app=claude-code\x07", Some(Idle)),
            ("\x1b]7501;state=clear\x07", None),
        ],
    );
}

/// Codex 0.180.0. It does not ask, and it has a record of its own for the trust in a folder.
#[test]
fn codex() {
    play(
        Agent::Codex,
        &[
            (
                "\x1b[c\x1b]7501;state=blocked:app=codex:kind=permission:id=startup/trust\x1b\\",
                TRUST,
            ),
            ("\x1b]7501;state=clear:id=startup/trust\x1b\\", None),
            ("\x1b]7501;state=idle:app=codex\x1b\\", Some(Idle)),
            ("\x1b]7501;state=working:app=codex\x1b\\", Some(Working)),
            ("\x1b]7501;state=done:app=codex\x1b\\", Some(Done)),
            // Somebody types, sends a command and refuses it with Esc.
            ("\x1b]7501;state=idle:app=codex\x1b\\", Some(Idle)),
            ("\x1b]7501;state=working:app=codex\x1b\\", Some(Working)),
            (
                "\x1b]7501;state=blocked:app=codex:kind=permission\x1b\\",
                APPROVAL,
            ),
            ("\x1b]7501;state=working:app=codex\x1b\\", Some(Working)),
            ("\x1b]7501;state=idle:app=codex\x1b\\", Some(Idle)),
            // An error of the API, then /quit.
            ("\x1b]7501;state=working:app=codex\x1b\\", Some(Working)),
            ("\x1b]7501;state=error:app=codex\x1b\\", Some(Error)),
            ("\x1b]7501;state=idle:app=codex\x1b\\", Some(Idle)),
            ("\x1b[c\x1b]7501;state=clear\x1b\\", None),
        ],
    );
}

/// Qwen Code 0.35.0. It says "done" after Esc and "error" after /clear, although the last turn was
/// good. It is shown as it is told: nobody here knows better.
#[test]
fn qwen_code() {
    play(
        Agent::Qwen,
        &[
            ("\x1b[c\x1b]7501;state=idle:app=qwen-code\x1b\\", Some(Idle)),
            ("\x1b]7501;state=working:app=qwen-code\x1b\\", Some(Working)),
            // A command, and Esc.
            (
                "\x1b]7501;state=blocked:kind=permission:app=qwen-code:msg=UGVybWlzc2lvbiBuZWVkZWQ6IFNoZWxs\x1b\\",
                APPROVAL,
            ),
            ("\x1b]7501;state=done:app=qwen-code\x1b\\", Some(Done)),
            ("\x1b]7501;state=working:app=qwen-code\x1b\\", Some(Working)),
            (
                "\x1b]7501;state=blocked:kind=question:app=qwen-code:msg=V2FpdGluZyBmb3IgeW91ciBhbnN3ZXI=\x1b\\",
                asks(Question),
            ),
            ("\x1b]7501;state=done:app=qwen-code\x1b\\", Some(Done)),
            // /clear, in a run with hooks.
            ("\x1b]7501;state=working:app=qwen-code\x1b\\", Some(Working)),
            (
                "\x1b]7501;state=error:app=qwen-code:msg=UmVxdWVzdCBmYWlsZWQ=\x1b\\",
                Some(Error),
            ),
            // An external editor in the whole window. Qwen says the same again after it.
            ("\x1b]7501;state=clear\x1b\\", None),
            ("\x1b[?1049h\x1b[?1049l", None),
            (
                "\x1b]7501;state=error:app=qwen-code:msg=UmVxdWVzdCBmYWlsZWQ=\x1b\\",
                Some(Error),
            ),
        ],
    );
}

/// Qwen Code 0.35.0 and 0.26.9 up to the prompt of bash. Only without a turn it clears its status.
#[test]
fn qwen_code_ends() {
    const START: &str = "\x1b[?1049h\x1b[?2004h\x1b]7501;state=idle:app=qwen-code\x1b\\";
    const WORKING: &str = "\x1b]7501;state=working:app=qwen-code\x1b\\";
    const DONE: &str = "\x1b]7501;state=done:app=qwen-code\x1b\\";
    const ERROR: &str = "\x1b]7501;state=error:app=qwen-code:msg=UmVxdWVzdCBmYWlsZWQ=\x1b\\";
    const END: &str = "\x1b[?2004l\x1b[?1049l\x1b]0;\x07\x1b]2;\x07\x1b[?2004h";
    for (last, status) in [(DONE, Done), (ERROR, Error)] {
        play(
            Agent::Qwen,
            &[
                (START, Some(Idle)),
                (WORKING, Some(Working)),
                (last, Some(status)),
                (END, None),
            ],
        );
    }
    let clear = format!("\x1b]7501;state=clear\x1b\\{END}");
    play(Agent::Qwen, &[(START, Some(Idle)), (&clear, None)]);
}

/// Antigravity 1.6.6. Only the first step is recorded: the rest needs a login, so it has the form
/// of the documentation. At its end it says "idle" and clears nothing.
#[test]
fn antigravity() {
    play(
        Agent::Antigravity,
        &[
            (
                "\x1b]7501;?\x07\x1b]7501;state=blocked:kind=auth:app=antigravity:msg=U2lnbiBpbiByZXF1aXJlZA==\x07",
                asks(Auth),
            ),
            (
                "\x1b]7501;state=idle:app=antigravity:title=dGVzdA==\x07",
                Some(Idle),
            ),
            (
                "\x1b]7501;state=working:app=antigravity:title=dGVzdA==\x07",
                Some(Working),
            ),
            (
                "\x1b]7501;state=blocked:kind=question:app=antigravity:msg=RmluaXNoIHNldHVw\x07",
                asks(Question),
            ),
            (
                "\x1b]7501;state=done:app=antigravity:msg=VGFzayBjb21wbGV0ZQ==\x07",
                Some(Done),
            ),
            ("\x1b]7501;state=error:app=antigravity\x07", Some(Error)),
            ("\x1b]7501;state=idle:app=antigravity\x07", Some(Idle)),
            ("\x1b]133;A\x07", None),
        ],
    );
}
