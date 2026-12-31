//! Qwen Code.

use super::*;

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

/// An editor in the whole window leaves the screen for Qwen, which stays on the ordinary one. Its own
/// end leaves the screen once more all the same.
#[test]
fn qwen_code_ends_after_an_editor() {
    const WORKING: &str = "\x1b]7501;state=working:app=qwen-code\x1b\\";
    const DONE: &str = "\x1b]7501;state=done:app=qwen-code\x1b\\";
    const EDITOR: &str = "\x1b[?1049h\x1b[?1049l";
    play(
        Agent::Qwen,
        &[
            ("\x1b[?1049h", None),
            (WORKING, Some(Working)),
            // In the middle of its work.
            (EDITOR, Some(Working)),
            (DONE, Some(Done)),
            ("\x1b]7501;state=clear\x1b\\", None),
            (EDITOR, None),
            (DONE, Some(Done)),
            // Without a word before it: the next report brings the status back.
            (EDITOR, None),
            (WORKING, Some(Working)),
            (DONE, Some(Done)),
            (
                "\x1b[?2004l\x1b[?1049l\x1b]0;\x07\x1b]2;\x07\x1b[?2004h",
                None,
            ),
        ],
    );
}
