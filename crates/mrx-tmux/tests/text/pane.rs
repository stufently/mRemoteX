//! What tmux says about the way to a pane.

use mrx_tmux::pane::{PaneProblem, PaneTarget, read, script};

use super::{KEY, mark, marked, text};

/// The session has the check of all other commands, and the pane one more.
#[test]
fn nothing_happens_without_the_check() {
    let target = PaneTarget { window: 4, pane: 5 };
    let text = text(&script(&KEY, target, &mark()));
    for part in [
        "'select-pane -t $3:@4.%5'",
        "'select-window -t $3:@4 ; ",
        "#{==:#{session_id},$3}",
        "#{==:#{session_created},1798300100}",
        "#{==:#{window_id},@4}",
        "#{m:*<%5>*,#{P:<#{pane_id}>}}",
        "#{m:*<%5>*,#{P:<#{pane_id}>,}}",
    ] {
        assert!(text.contains(part), "{part}");
    }
    assert_eq!(text.matches("if-shell -F -t ").count(), 3);
}

#[test]
fn the_answer_says_what_is_missing() {
    let nothing = "~R\nno server running on /tmp/tmux-1002/default\n~END\n";
    for (stdout, stderr, expected) in [
        ("~SESSION\n~PANE\n~R0\n~END\n", "", Ok(())),
        ("~SESSION\n~R0\n~END\n", "", Err(PaneProblem::PaneGone)),
        ("~R0\n~END\n", "", Err(PaneProblem::SessionGone)),
        ("~R1\n~END\n", nothing, Err(PaneProblem::SessionGone)),
        ("~R1\n~END\n", "~R\nwhat?\n~END\n", Err(PaneProblem::Failed)),
        // An error after the first look, and an answer that was cut.
        ("~SESSION\n~R1\n~END\n", "", Err(PaneProblem::Failed)),
        ("~SESSION\n~PANE\n~R1\n~END\n", "", Err(PaneProblem::Failed)),
        ("~SESSION\n", "", Err(PaneProblem::Failed)),
        ("~NOTMUX\n", "", Err(PaneProblem::Failed)),
    ] {
        let stdout = marked(&format!("~BEGIN\n{stdout}"));
        let answer = read(&mark(), &stdout, &marked(stderr));
        assert_eq!(answer, expected, "{stdout:?}");
    }
    assert_eq!(read(&mark(), b"what?", b""), Err(PaneProblem::Failed));
}
