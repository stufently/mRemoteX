//! OpenCode 2.7.0, with another number of the session.

use mrx_agent::Reason::Question;
use mrx_agent::Status::{Idle, Working};
use mrx_core::Agent;

use super::{APPROVAL, asks, play};

/// It waits for no answer. The end of a turn and an error are both "idle" for a terminal, so a tab
/// without tmux cannot show them.
#[test]
fn opencode() {
    play(
        Agent::OpenCode,
        &[
            (
                "\x1b]7501;?\x1b\\\x1b]7501;state=idle:app=opencode\x1b\\",
                Some(Idle),
            ),
            (
                "\x1b]7501;state=working:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\\x1b]7501;state=working:id=ses_0123456789abcdefghijABCDEF:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\",
                Some(Working),
            ),
            (
                "\x1b]7501;state=clear:id=ses_0123456789abcdefghijABCDEF\x1b\\\x1b]7501;state=idle:app=opencode\x1b\\",
                Some(Idle),
            ),
            // A command, and somebody allows it.
            (
                "\x1b]7501;state=working:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\\x1b]7501;state=working:id=ses_0123456789abcdefghijABCDEF:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\",
                Some(Working),
            ),
            (
                "\x1b]7501;state=blocked:kind=permission:app=opencode:title=U3R1YiB0aXRsZQ==:msg=UGVybWlzc2lvbiBuZWVkcyBpbnB1dA==\x1b\\\x1b]7501;state=blocked:id=ses_0123456789abcdefghijABCDEF:kind=permission:app=opencode:title=U3R1YiB0aXRsZQ==:msg=UGVybWlzc2lvbiBuZWVkcyBpbnB1dA==\x1b\\",
                APPROVAL,
            ),
            (
                "\x1b]7501;state=working:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\\x1b]7501;state=working:id=ses_0123456789abcdefghijABCDEF:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\",
                Some(Working),
            ),
            (
                "\x1b]7501;state=clear:id=ses_0123456789abcdefghijABCDEF\x1b\\\x1b]7501;state=idle:app=opencode\x1b\\",
                Some(Idle),
            ),
            (
                "\x1b]7501;state=working:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\\x1b]7501;state=working:id=ses_0123456789abcdefghijABCDEF:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\",
                Some(Working),
            ),
            (
                "\x1b]7501;state=blocked:kind=question:app=opencode:title=U3R1YiB0aXRsZQ==:msg=SW5wdXQgbmVlZHMgcmVzcG9uc2U=\x1b\\\x1b]7501;state=blocked:id=ses_0123456789abcdefghijABCDEF:kind=question:app=opencode:title=U3R1YiB0aXRsZQ==:msg=SW5wdXQgbmVlZHMgcmVzcG9uc2U=\x1b\\",
                asks(Question),
            ),
            (
                "\x1b]7501;state=working:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\\x1b]7501;state=working:id=ses_0123456789abcdefghijABCDEF:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\",
                Some(Working),
            ),
            (
                "\x1b]7501;state=clear:id=ses_0123456789abcdefghijABCDEF\x1b\\\x1b]7501;state=idle:app=opencode\x1b\\",
                Some(Idle),
            ),
            // An error of the API, then /exit.
            (
                "\x1b]7501;state=working:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\\x1b]7501;state=working:id=ses_0123456789abcdefghijABCDEF:app=opencode:title=U3R1YiB0aXRsZQ==\x1b\\",
                Some(Working),
            ),
            (
                "\x1b]7501;state=clear:id=ses_0123456789abcdefghijABCDEF\x1b\\\x1b]7501;state=idle:app=opencode\x1b\\",
                Some(Idle),
            ),
            ("\x1b]7501;state=clear\x1b\\", None),
        ],
    );
}
