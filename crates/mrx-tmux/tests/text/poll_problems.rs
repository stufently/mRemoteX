//! Polls without sessions and answers that are worth nothing.

use mrx_tmux::Version;
use mrx_tmux::poll::{PollProblem, read};

use super::poll::{answer, found, pane};
use super::{N, mark, marked};

fn problem(stdout: &[u8], stderr: &str) -> PollProblem {
    match read(&mark(), stdout, &marked(stderr)) {
        Ok(found) => panic!("{} sessions", found.sessions.len()),
        Err(problem) => problem,
    }
}

/// tmux 3.0 and newer without a server: every call fails.
fn nothing(exit_unattached: &str) -> Vec<u8> {
    marked(&format!(
        "~BEGIN\n~Vtmux 3.6\n~P1\n~C1\n~X{exit_unattached}\n~T1798300200\n~END\n"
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
        let denied = "error connecting to /tmp/tmux-1002/default (Permission denied)";
        let stderr = format!("{denied}\n~P\n{stderr}\n~C\n{denied}\n~X\n{denied}\n");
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
        // A login shell and the other calls say something else.
        let other = "no server running on /tmp/tmux-1002/default";
        let stderr = format!("{other}\n~P\n{stderr}\n~C\n{other}\n~X\n{other}\n");
        assert_eq!(problem(&nothing(""), &stderr), expected, "{stderr}");
    }
    // Nobody knows who has written this.
    let nobody = "no server running on /tmp/tmux-1002/default\n";
    for stderr in [nobody.to_owned(), format!("P\n{nobody}~END\n")] {
        let problem = problem(&nothing(""), &stderr);
        assert_eq!(problem, PollProblem::Garbled, "{stderr}");
    }
    // Here is a session, and tmux says that there is none.
    let stdout = String::from_utf8(answer(&pane("x"), "")).unwrap();
    let stdout = stdout.replace(&format!("{N}P0\n"), &format!("{N}P1\n"));
    let stderr = format!("~P\n{nobody}~C\n~X\n");
    assert_eq!(problem(stdout.as_bytes(), &stderr), PollProblem::Garbled);
}

#[test]
fn a_part_that_comes_twice_spoils_the_answer() {
    let whole = String::from_utf8(answer(&pane("x"), "")).unwrap();
    for part in ["Vtmux 3.4", "P0", "C0", "Xoff", "T1798300200"] {
        let part = format!("{N}{part}\n");
        let twice = whole.replace(&part, &part.repeat(2));
        assert_ne!(twice, whole);
        assert_eq!(
            problem(twice.as_bytes(), ""),
            PollProblem::Garbled,
            "{part}"
        );
    }
}

#[test]
fn a_version_that_makes_no_sense_spoils_the_answer() {
    let whole = String::from_utf8(answer(&pane("x"), "")).unwrap();
    for version in [
        "",
        " ",
        "3",
        "3.",
        ".4",
        "3.x",
        "+3.4",
        "next-",
        "next-3",
        "99999999999.1",
        "3.4 ?",
        "?",
        "\u{fffd}",
    ] {
        let stdout = whole.replace("tmux 3.4", &format!("tmux {version}"));
        let problem = problem(stdout.as_bytes(), "");
        assert_eq!(problem, PollProblem::Garbled, "{version:?}");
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
    let client = marked("~[812~1798300000~900~$3~@4~%5~]\n");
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
    let good = "<812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n";
    for bad in [
        // One field less, one more.
        "<812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~1~0~sh~>\n",
        "<812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~y~1~0~sh~>\n",
        "<812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~~0~sh~>\n",
        "<812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~y\n",
        "[812~1798300000~900~$3~@4~%5~y\n",
        "[812~1798300000~900~$3~]\n",
        // Not numbers, or without their sign.
        "<+812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n",
        "<~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n",
        "<99999999999~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n",
        "<812~1798300000~3~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n",
        // The same number with another creation, and another server.
        "<812~1798300000~$3~1798300101~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n",
        "<813~1798300000~$4~1798300100~1~@4~%5~0~/dev/pts/5~bash~~~~~0~x~1~0~sh~>\n",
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
