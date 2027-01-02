//! The lines of the window under the output of a session.

use mrx_term::Offers;

use super::*;

enum Step {
    Line(&'static str),
    /// Another try, which can write something.
    Try(&'static str),
}

#[test]
fn a_line_is_repeated_only_under_new_output() {
    use Step::{Line, Try};
    for (steps, shown) in [
        (&[Line("no"), Try(""), Line("no")][..], &["no"][..]),
        (
            &[Line("no"), Try(""), Line("no"), Try(""), Line("no")],
            &["no"],
        ),
        (&[Line("lost"), Try(""), Line("no")], &["lost", "no"]),
        (
            &[Line("lost"), Try(""), Line("no"), Try(""), Line("lost")],
            &["lost", "no", "lost"],
        ),
        (
            &[Line("no"), Try("motd"), Line("no")],
            &["no", "motd", "no"],
        ),
        (
            &[Line("no"), Try(""), Line("no"), Try("motd")],
            &["no", "motd"],
        ),
    ] {
        let shared = SharedTerminal::new(TerminalModel::new(
            GridSize::new(40, 8),
            100,
            Offers::default(),
        ));
        for step in steps {
            match step {
                Line(line) => shared.write_line(line),
                Try(output) => {
                    shared.new_line();
                    shared.feed(output.as_bytes());
                }
            }
        }
        let screen = shared.model.lock().screen();
        let lines = (0..8).map(|row| screen.line_text(row).trim_end().to_owned());
        let lines: Vec<_> = lines.filter(|line| !line.is_empty()).collect();
        assert_eq!(lines, shown);
    }
}
