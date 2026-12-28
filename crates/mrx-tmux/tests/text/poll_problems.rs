//! Polls without sessions and answers that are worth nothing.

use mrx_tmux::Version;
use mrx_tmux::poll::{PollProblem, read};

use super::poll::{answer, found, pane};
use super::{N, mark, marked};

fn problem(stdout: &[u8], stderr: &str) -> PollProblem {
    match read(&mark(), stdout, stderr.as_bytes()) {
        Ok(found) => panic!("{} sessions", found.sessions.len()),
        Err(problem) => problem,
    }
}

/// tmux 3.0 and newer without a server: every call fails.
fn nothing(exit_unattached: &str) -> Vec<u8> {
    marked(&format!(
        "~BEGIN\n~Vtmux 3.6\n~P1\n~C1\n~X{exit_unattached}\n~END\n"
    ))
}

#[test]
fn no_server_and_no_sessions_are_no_problem() {
    for (stderr, exit_unattached, known) in [
        ("no server running on /tmp/tmux-1002/default", "", None),
        (
            "error connecting to /tmp/tmux-1002/default (No such file or directory)",
            "",
            None,
        ),
        ("no current target", "off", Some(false)),
        ("no current target", "on", Some(true)),
    ] {
        let stderr = format!("rc: Permission denied\n{stderr}\n{stderr}\n");
        let found = found(&nothing(exit_unattached), &stderr);
        assert!(found.sessions.is_empty());
        assert_eq!(found.version, Version { major: 3, minor: 6 });
        assert_eq!(found.clients, None);
        assert_eq!(found.exit_unattached, known, "{stderr}");
    }
}

#[test]
fn errors_of_tmux() {
    for (stderr, expected) in [
        (
            "error connecting to /tmp/tmux-1002/default (Permission denied)",
            PollProblem::NotAllowed,
        ),
        (
            "error creating /denied/tmux-1002 (Permission denied)",
            PollProblem::NotAllowed,
        ),
        (
            "directory /denied/tmux-1002 has unsafe permissions",
            PollProblem::NotAllowed,
        ),
        ("server exited unexpectedly", PollProblem::Garbled),
        ("", PollProblem::Garbled),
    ] {
        assert_eq!(problem(&nothing(""), stderr), expected, "{stderr}");
    }
}

#[test]
fn no_tmux_or_an_old_one() {
    let stdout = format!("{N}BEGIN\n{N}NOTMUX\n");
    assert_eq!(problem(stdout.as_bytes(), ""), PollProblem::NoTmux);

    for version in ["2.9", "2.9a", "1.8"] {
        let stdout = String::from_utf8(answer(&pane("x"), "")).unwrap();
        let stdout = stdout.replace("tmux 3.4", &format!("tmux {version}"));
        assert_eq!(problem(stdout.as_bytes(), ""), PollProblem::TooOld);
    }
}

#[test]
fn an_answer_that_was_cut_says_nothing() {
    let client = marked("~[812~1798300000~900~$3~]\n");
    let whole = answer(&pane("x"), &String::from_utf8(client).unwrap());
    for length in 0..whole.len() {
        assert_eq!(
            problem(&whole[..length], ""),
            PollProblem::Garbled,
            "{length}"
        );
    }
    found(&whole, "");
}

#[test]
fn a_part_that_does_not_fit_spoils_the_answer() {
    let good = "<812~1798300000~$3~1798300100~1~@4~%5~0~x~>\n";
    for bad in [
        // One field less, one more.
        "<812~1798300000~$3~1798300100~1~@4~%5~0~>\n",
        "<812~1798300000~$3~1798300100~1~@4~%5~0~x~y~>\n",
        // Not numbers, or without their sign.
        "<+812~1798300000~$3~1798300100~1~@4~%5~0~x~>\n",
        "<~1798300000~$3~1798300100~1~@4~%5~0~x~>\n",
        "<99999999999~1798300000~$3~1798300100~1~@4~%5~0~x~>\n",
        "<812~1798300000~3~1798300100~1~@4~%5~0~x~>\n",
        // The same number with another creation, and another server.
        "<812~1798300000~$3~1798300101~1~@4~%5~0~x~>\n",
        "<813~1798300000~$4~1798300100~1~@4~%5~0~x~>\n",
        "SOMETHING\n",
    ] {
        let bad = bad.replace('~', N);
        let panes = format!("{N}{}{N}{bad}", good.replace('~', N));
        assert_eq!(
            problem(&answer(&panes, ""), ""),
            PollProblem::Garbled,
            "{bad}"
        );
    }
}
