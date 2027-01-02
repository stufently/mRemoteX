//! Long strings for the terminal that nobody draws.

use mrx_term::Programs;

use super::*;

/// For a server that may copy.
const CLIPBOARD: Offers = Offers {
    clipboard: true,
    programs: Programs::Ignore,
    messages: false,
};

/// Nobody takes what the programs say.
#[test]
fn reports_do_not_pile_up() {
    let offers = Offers {
        clipboard: false,
        programs: Programs::Answer,
        messages: false,
    };
    let mut model = TerminalModel::new(GridSize::new(80, 24), 0, offers);
    let report = format!("\x1b]7501;state=working:msg={}\x07", "QUFB".repeat(600));
    // The buffers of the parser stay, with any output.
    model.feed(report.as_bytes());
    drop(model.take_programs());
    let before = LIVE.get();
    PEAK.set(before);
    for _ in 0..10_000 {
        model.feed(report.as_bytes());
    }
    // 64 of them, and the one that has just come.
    let limit = 65 * 4096;
    let peak = PEAK.get() - before;
    assert!(peak <= limit, "{peak} bytes at once");
    // One that never ends.
    model.feed(b"\x1b]7501;state=");
    for _ in 0..100 {
        model.feed(&[b'x'; 10_000]);
    }
    let live = LIVE.get() - before;
    assert!(live <= limit, "{live} bytes stay");
    drop(model.take_programs());
    let live = LIVE.get() - before;
    assert_eq!(live, 0, "bytes stay");
}

/// What a server sends for the clipboard, up to a limit of one mebibyte for each text.
#[test]
fn copied_text_does_not_pile_up() {
    const LIMIT: isize = 1024 * 1024;
    let mebibyte = "QUFB".repeat(LIMIT as usize / 4);
    let rows = [
        // The text and the end, how often, and how much stays.
        ("one that never ends", "", 100, LIMIT / 100),
        (
            "a new one for each that has no end",
            "\x1b]52;c;",
            20,
            LIMIT,
        ),
        ("whole texts", "\x07\x1b]52;c;", 20, LIMIT),
    ];
    for (what, end, times, stays) in rows {
        let mut model = TerminalModel::new(GridSize::new(80, 24), 0, CLIPBOARD);
        model.feed(b"\x1b]52;c;");
        let before = LIVE.get();
        PEAK.set(before);
        for _ in 0..times {
            model.feed(mebibyte.as_bytes());
            model.feed(end.as_bytes());
        }
        let live = LIVE.get() - before;
        assert!(live <= stays, "{what}: {live} bytes stay");
        // The last text, the next one, and its copy while the buffer grows or is decoded.
        let peak = PEAK.get() - before;
        assert!(peak <= 3 * LIMIT, "{what}: {peak} bytes at once");
    }
    // The end of the connection.
    let mut model = TerminalModel::new(GridSize::new(80, 24), 0, CLIPBOARD);
    let before = LIVE.get();
    model.feed(b"\x1b]52;c;");
    model.feed(mebibyte.as_bytes());
    assert!(LIVE.get() - before >= LIMIT, "it is kept until then");
    model.feed(b"\x18");
    let live = LIVE.get() - before;
    assert!(live <= LIMIT / 100, "{live} bytes stay");
}
