//! The command of a tab and its first line.

use mrx_tmux::Version;
use mrx_tmux::attach::{FirstLine, command};
use mrx_tmux::pane::PaneTarget;

use super::{KEY, N, OTHER, mark};

#[test]
fn the_command_names_the_session_by_all_its_numbers() {
    let command = |minor| command(&KEY, None, &Version { major: 3, minor }, &mark());
    let text = command(4);
    for part in [
        "'attach-session -t $3'",
        "#{==:#{session_id},$3}",
        "#{==:#{pid},812}",
        "#{==:#{start_time},1798300000}",
        "#{==:#{session_created},1798300100}",
    ] {
        assert!(text.contains(part), "{part}");
    }
    let braces = |c| text.matches(c).count();
    assert_eq!(braces('{'), braces('}'));
    // An error in the versions that do not know it.
    for (minor, features) in [
        (0, " -u if-shell"),
        (2, " -u if-shell"),
        (3, " -u -T RGB if-shell"),
        (4, " -u -T RGB,hyperlinks if-shell"),
        (9, " -u -T RGB,hyperlinks if-shell"),
    ] {
        assert!(command(minor).contains(features), "3.{minor}");
    }
}

/// The checks are those of `pane::script`, and without a pane nothing of it is there.
#[test]
fn a_pane_comes_before_the_session() {
    let target = PaneTarget { window: 4, pane: 5 };
    let command = |pane| command(&KEY, pane, &Version { major: 3, minor: 4 }, &mark());
    let (plain, text) = (command(None), command(Some(target)));
    assert!(!plain.contains("select-"), "{plain}");
    let place = |part: &str| text.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(place("\"$7\"") < place("\"$1\""));
    for part in ["'select-pane -t $3:@4.%5'", "'select-window -t $3:@4'"] {
        place(part);
    }
}

/// Feeds the output in pieces of this size, until there is an answer.
fn feed(output: &[u8], size: usize) -> Option<(Option<u32>, Vec<u8>)> {
    let mut line = FirstLine::new(&mark());
    let mut pieces = output.chunks(size);
    let (pid, mut rest) = pieces.by_ref().find_map(|piece| line.feed(piece))?;
    rest.extend(pieces.flatten());
    Some((pid, rest))
}

#[test]
fn the_first_line_is_found_however_it_is_cut() {
    let screen = "\x1b[?1049h☃\r\n";
    // A shell with "set -v" also shows the command itself.
    let echo = format!("printf \"{N}%s\\n\"\r\n{OTHER}7\r\n{N}\r\n{N}99999999999\r\n");
    let long = "x".repeat(4000) + "\r\n";
    for before in ["", "Welcome!\r\n", "no line break ", &echo, &long] {
        let output = format!("{before}{N}4711\r\n{screen}");
        for size in [1, 2, 7, 21, 1000, output.len()] {
            let (pid, rest) = feed(output.as_bytes(), size).unwrap();
            assert_eq!(pid, Some(4711), "{size}");
            assert_eq!(rest, screen.as_bytes(), "{size}");
        }
    }
}

#[test]
fn without_the_line_all_output_is_given_back() {
    // The line comes one byte too late.
    let late = "x".repeat(4096 - N.len() - 5) + N + "4711\r\n";
    let flood = "y".repeat(20_000);
    // tmux has dropped the line.
    let lost = "Welcome!\r\n\x1b[?1049h\x1b[H$ ".to_owned();
    // What is on the screen can look like it.
    let inside = format!("\x1b[?1049h{N}4711\r\n");
    for output in [late, flood, lost, inside] {
        for size in [1, 1000, output.len()] {
            let (pid, rest) = feed(output.as_bytes(), size).unwrap();
            assert_eq!(pid, None);
            assert!(rest == output.as_bytes(), "{size}");
        }
    }

    let short = b"This account is currently not available.\r\n";
    let mut line = FirstLine::new(&mark());
    assert_eq!(line.feed(short), None);
    assert_eq!(line.into_held(), short);
}
