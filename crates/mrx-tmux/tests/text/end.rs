//! The end of a session.

use mrx_tmux::end::{EndProblem, read, script};

use super::{KEY, mark, marked, text};

#[test]
fn only_this_session_is_ended() {
    let script = text(&script(&KEY, &mark()));
    assert!(script.contains("'kill-session -t $3'"));
    assert!(script.contains("#{==:#{session_created},1798300100}"));
}

#[test]
fn how_it_went() {
    let no_server = "no server running on /tmp/tmux-1002/default\n";
    let denied = "error connecting to /tmp/tmux-1002/default (Permission denied)\n";
    let after_mark = |text: &str| format!("{text}~R\n{text}");
    let hidden = format!("{no_server}~R\n");
    for (stdout, stderr, result) in [
        ("~BEGIN\n~R0\n~END\n", "", Ok(())),
        ("~BEGIN\n~GONE\n~R0\n~END\n", "", Err(EndProblem::Gone)),
        (
            "~BEGIN\n~R1\n~END\n",
            &after_mark(no_server),
            Err(EndProblem::Gone),
        ),
        (
            "~BEGIN\n~R1\n~END\n",
            &after_mark(denied),
            Err(EndProblem::Failed),
        ),
        // Written by the login shell, or by nobody knows whom.
        ("~BEGIN\n~R1\n~END\n", &hidden, Err(EndProblem::Failed)),
        ("~BEGIN\n~R1\n~END\n", no_server, Err(EndProblem::Failed)),
        ("~BEGIN\n~R1\n~END\n", "", Err(EndProblem::Failed)),
        ("~BEGIN\n~NOTMUX\n", "", Err(EndProblem::Failed)),
        ("~BEGIN\n", "", Err(EndProblem::Failed)),
        ("", no_server, Err(EndProblem::Failed)),
    ] {
        let ended = read(&mark(), &marked(stdout), &marked(stderr));
        assert_eq!(ended, result, "{stdout} {stderr}");
    }
}
