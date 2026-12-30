//! What programs say about themselves, OSC 7501, and the prompt of a shell, OSC 133;A.

use mrx_agent::program::Records;
use mrx_term::ProgramEvent;

use super::*;

const ANSWER: &[u8] = b"\x1b]7501;?:states=idle,working,done,blocked,error\
    :kinds=permission,question,auth\x1b\\";

pub fn terminal(programs: Programs) -> TerminalModel {
    let offers = Offers {
        clipboard: false,
        programs,
    };
    TerminalModel::new(GridSize::new(80, 24), 100, offers)
}

/// The text of each report, and "prompt".
fn take(t: &mut TerminalModel) -> Vec<String> {
    let events = t.take_programs().into_iter();
    let texts = events.map(|event| match event {
        ProgramEvent::Report(report) => String::from_utf8(report).unwrap(),
        ProgramEvent::Prompt => "prompt".into(),
        ProgramEvent::ScreenLeft => "screen left".into(),
    });
    texts.collect()
}

/// Claude and Antigravity take a later answer for none.
#[test]
fn the_answer_comes_in_its_turn() {
    let attributes: &[u8] = b"\x1b[?6c";
    let rows: [(&[u8], Vec<&[u8]>); 5] = [
        (b"\x1b]7501;?\x07\x1b[c", vec![ANSWER, attributes]),
        (b"\x1b]7501;?\x1b\\\x1b[c", vec![ANSWER, attributes]),
        (b"\x1b[c\x1b]7501;?\x07", vec![attributes, ANSWER]),
        (
            b"\x1b[5n\x1b]7501;?\x07\x1b[6n\x1b]7501;?\x07",
            vec![b"\x1b[0n", ANSWER, b"\x1b[1;1R", ANSWER],
        ),
        // No question, or one that was cut off.
        (
            b"\x1b]7501;?:x=1\x07\x1b]7501;?\x18\x1b]7501;?\x1b[c",
            vec![attributes],
        ),
    ];
    for (output, expected) in rows {
        let expected = expected.concat();
        for split in 0..=output.len() {
            let mut t = terminal(Programs::Answer);
            let mut reply = t.feed(&output[..split]);
            reply.extend(t.feed(&output[split..]));
            let what = String::from_utf8_lossy(output);
            assert_eq!(reply, expected, "{what:?} split at {split}");
        }
    }
}

#[test]
fn only_whole_sequences_count() {
    let rows: [(&str, &[&str]); 14] = [
        ("\x1b]7501;state=idle\x07", &["state=idle"]),
        ("\x1b]7501;state=idle\x1b\\", &["state=idle"]),
        ("\x1b]7501;a=1\x07\x1b]7501;b=я\x07", &["a=1", "b=я"]),
        ("\x1b]7501;state=idle\x18", &[]),
        ("\x1b]7501;state=idle\x1a", &[]),
        ("\x1b]7501;state=idle\x1b[m", &[]),
        ("\x1b]7502;state=idle\x07", &[]),
        ("\x1b]2;7501;state=idle\x07", &[]),
        ("\x1b]133;A\x07", &["prompt"]),
        ("\x1b]133;A;k=i\x1b\\", &["prompt"]),
        // Nothing of before counts.
        (
            "\x1b]7501;a=1\x07\x1b]133;A\x07\x1b]7501;b=2\x07",
            &["prompt", "b=2"],
        ),
        (
            "\x1b]133;B\x07\x1b]133;C;A\x07\x1b]133;AB\x07\x1b]133;\x07",
            &[],
        ),
        ("\x1b]133;A\x18", &[]),
        ("\x1b]1337;A\x07", &[]),
    ];
    for (output, expected) in rows {
        let output = format!("{output}after").into_bytes();
        for split in 0..=output.len() {
            let mut t = terminal(Programs::Answer);
            let mut reply = t.feed(&output[..split]);
            reply.extend(t.feed(&output[split..]));
            let what = String::from_utf8_lossy(&output).into_owned();
            assert!(reply.is_empty(), "{what:?}");
            assert_eq!(take(&mut t), expected, "{what:?} split at {split}");
            assert!(take(&mut t).is_empty(), "{what:?}: once");
            assert_eq!(t.screen().line_text(0), "after", "{what:?}");
        }
    }
}

/// A full reset, RIS, also ends the string that it comes in, as it does for the parser.
#[test]
fn a_full_reset_leaves_no_agent() {
    let rows: [(&str, &[&str]); 9] = [
        ("\x1bc", &["prompt"]),
        ("\x1b]7501;a=1\x07\x1bc", &["prompt"]),
        ("\x1bc\x1b]7501;a=1\x07", &["prompt", "a=1"]),
        ("\x1b]7501;a=1\x07\x1b]7501;b=2\x1bc", &["prompt"]),
        ("\x1b]2;title\x1bc", &["prompt"]),
        // A soft reset, a character set, a letter, and an ESC that was cut off.
        ("\x1b]7501;a=1\x07\x1b[!p", &["a=1"]),
        ("\x1b]7501;a=1\x07\x1b(c", &["a=1"]),
        ("\x1b]7501;a=c\x07c\r", &["a=c"]),
        ("\x1b]7501;a=1\x07\x1b\x18c\r", &["a=1"]),
    ];
    for (output, expected) in rows {
        let output = output.as_bytes();
        for split in 0..=output.len() {
            let mut t = terminal(Programs::Answer);
            t.feed(&output[..split]);
            t.feed(&output[split..]);
            let what = String::from_utf8_lossy(output);
            assert_eq!(take(&mut t), expected, "{what:?} split at {split}");
        }
        for programs in [Programs::Drop, Programs::Ignore] {
            let mut t = terminal(programs);
            t.feed(output);
            assert!(take(&mut t).is_empty(), "{programs:?}");
        }
    }
}

#[test]
fn the_end_of_the_alternate_screen_comes_in_its_turn() {
    let rows: [(&str, &[&str]); 6] = [
        (
            "\x1b[?1049h\x1b]7501;a=1\x07\x1b[?1049l",
            &["a=1", "screen left"],
        ),
        // An editor: what the program says after it is newer.
        (
            "\x1b[?1049h\x1b]7501;a=1\x07\x1b[?1049l\x1b]7501;b=2\x07",
            &["a=1", "screen left", "b=2"],
        ),
        (
            "\x1b[?1049h\x1b]7501;a=1\x07\x1b[?25;1049l",
            &["a=1", "screen left"],
        ),
        ("\x1b[?1049h\x1b]7501;a=1\x07\x1b[?2004l", &["a=1"]),
        ("\x1b]7501;a=1\x07\x1b[?1049l", &["a=1"]),
        ("\x1b]7501;a=1\x07\x1b[?1049h", &["a=1"]),
    ];
    for (output, expected) in rows {
        let output = output.as_bytes();
        for split in 0..=output.len() {
            let mut t = terminal(Programs::Answer);
            t.feed(&output[..split]);
            t.feed(&output[split..]);
            let what = String::from_utf8_lossy(output);
            assert_eq!(take(&mut t), expected, "{what:?} split at {split}");
        }
    }
}

/// tmux 3.9 passes on what its active pane says if it gets an answer, and the poll has it already.
#[test]
fn tmux_and_local_shells_get_no_answer() {
    let output = b"\x1b]7501;?\x07\x1b]7501;state=idle:app=codex\x1b\\\x1b]133;A\x07\x1b[cafter";
    for programs in [Programs::Drop, Programs::Ignore] {
        let mut t = terminal(programs);
        assert_eq!(t.feed(output), b"\x1b[?6c", "{programs:?}");
        assert!(take(&mut t).is_empty(), "{programs:?}");
        assert_eq!(t.screen().line_text(0), "after", "{programs:?}");
    }
    // The tab shows a session of tmux now, even in the middle of a report.
    let mut t = terminal(Programs::Answer);
    t.feed(b"\x1b]7501;state=idle\x07\x1b]7501;state=");
    t.set_programs(Programs::Drop);
    assert!(t.feed(b"done\x07\x1b]7501;?\x07after").is_empty());
    assert!(take(&mut t).is_empty());
    assert_eq!(t.screen().line_text(0), "after");
}

#[test]
fn a_sequence_has_4096_bytes_at_most() {
    for (end, room) in [("\x07", 4088), ("\x1b\\", 4087)] {
        for (more, count) in [(0, 1), (1, 0), (2, 0), (100_000, 0)] {
            let mut t = terminal(Programs::Answer);
            let report = "x".repeat(room + more);
            t.feed(format!("\x1b]7501;{report}{end}after").as_bytes());
            assert_eq!(take(&mut t).len(), count, "{end:?} {more}");
            assert_eq!(t.screen().line_text(0), "after");
        }
    }
}

#[test]
fn the_newest_of_many_reports_stay() {
    let mut t = terminal(Programs::Answer);
    let all: String = (0..1000).map(|n| format!("\x1b]7501;n={n}\x07")).collect();
    t.feed(all.as_bytes());
    let newest: Vec<_> = (936..1000).map(|n| format!("n={n}")).collect();
    assert_eq!(take(&mut t), newest);
}

/// The agent was killed and could not say that it is gone.
#[test]
fn a_prompt_ends_the_agent() {
    let mut t = terminal(Programs::Answer);
    let mut records = Records::default();
    for (output, is_there) in [
        ("\x1b]7501;state=done:app=codex\x07", true),
        ("Killed\r\n\x1b]133;A\x07$ ", false),
        ("\x1b]7501;state=idle:app=codex\x07", true),
        ("\x1bc", false),
        ("\x1b]7501;state=idle:app=codex\x07", true),
        ("\x1b]7501;state=working:app=codex\x07\x1b]133;A\x07", false),
    ] {
        t.feed(output.as_bytes());
        for event in t.take_programs() {
            records.apply(event);
        }
        assert_eq!(records.raw().is_some(), is_there, "{output:?}");
    }
}
