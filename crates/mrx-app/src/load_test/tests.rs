use super::*;
use crate::alerts::{Outcome, Permission, Told};

use mrx_term::GridSize;

const MB: u64 = 1024 * 1024;

/// This many lines of `yes` are a flood, just.
const ENOUGH: usize = (MB as usize).div_ceil(3);

fn yes(lines: usize) -> Vec<u8> {
    b"y\r\n".repeat(lines)
}

fn after(start: Instant, seconds: f64) -> Instant {
    start + Duration::from_secs_f64(seconds)
}

fn flood(memory: u64) -> (Flood, Arc<Traffic>, Instant) {
    let traffic = Arc::new(Traffic::default());
    let start = Instant::now();
    (
        Flood::start(7, traffic.clone(), memory, start),
        traffic,
        start,
    )
}

#[test]
fn commands_end_by_themselves_and_do_not_show_the_control_line() {
    assert_eq!(
        FILL_SCROLLBACK,
        "for i in $(seq 10100); do printf '%0119d\\n' \"$i\"; done\r"
    );
    assert_eq!(
        FLOOD,
        "timeout 60 yes; test $? -eq 124 && echo flood-$((40+2))\r"
    );
    let (_, traffic, start) = flood(0);
    traffic.record(FLOOD.as_bytes(), start);
    assert!(!traffic.counts().unwrap().complete);
}

#[test]
fn flood_measures_until_the_control_line() {
    let (mut flood, traffic, start) = flood(100 * MB);
    traffic.record(
        b"$ timeout 60 yes; test $? -eq 124 && echo flood-$((40+2))\r\n",
        after(start, 0.1),
    );
    traffic.record(&yes(ENOUGH), after(start, 0.2));
    flood.tick(130 * MB, after(start, 1.));
    traffic.record(&yes(1000), after(start, 2.7));
    flood.tick(110 * MB, after(start, 3.));
    assert!(flood.is_running());

    // The control line is cut into two packets.
    traffic.record(&yes(1000), after(start, 60.));
    traffic.record(b"y\r\nflood-", after(start, 60.1));
    traffic.record(b"42\r\n$ ", after(start, 60.2));
    // What follows does not belong to the flood.
    traffic.record(&[b'x'; 5000], after(start, 60.5));
    flood.tick(120 * MB, after(start, 61.));
    assert!(!flood.is_running());
    assert_eq!(flood.report().memory_after, None);
    flood.tick(500 * MB, after(start, 62.));
    flood.tick(105 * MB, after(start, 66.));
    flood.tick(600 * MB, after(start, 67.));

    let report = flood.report();
    assert!(report.control_line);
    assert_eq!(report.validity, Validity::Valid);
    assert_eq!(report.seconds, 60);
    assert_eq!(report.longest_pause, Duration::from_millis(57_300));
    assert_eq!(report.bytes, 59 + 3 * (ENOUGH as u64 + 2000) + 9 + 6);
    assert_eq!(report.memory_before, 100 * MB);
    assert_eq!(report.memory_max, 130 * MB);
    assert_eq!(report.memory_after, Some(105 * MB));
}

#[test]
fn flood_without_the_control_line_ends_too() {
    let (mut stopped, traffic, start) = flood(MB);
    traffic.record(b"y\r\n^C\r\n$ ", after(start, 10.));
    stopped.tick(MB, after(start, 59.));
    assert!(stopped.is_running());
    stopped.tick(MB, after(start, 60.));
    let report = stopped.report();
    assert!(!report.running && !report.control_line);
    assert_eq!(report.validity, Validity::NoControlLine);
    assert_eq!(report.longest_pause, Duration::from_secs(50));

    // A slow link still delivers after the minute.
    let (mut slow, traffic, start) = flood(MB);
    traffic.record(b"y\r\n", after(start, 70.));
    slow.tick(MB, after(start, 80.));
    assert!(slow.is_running());

    slow.tab_ended(8, after(start, 81.));
    assert!(slow.is_running(), "another tab");
    slow.tab_ended(7, after(start, 82.));
    assert!(!slow.is_running());
    assert!(!slow.report().control_line);
}

#[test]
fn a_flood_that_ended_too_early_is_not_valid() {
    for (seconds, validity) in [
        (1., Validity::TooShort),
        (54.9, Validity::TooShort),
        (55., Validity::Valid),
    ] {
        let (mut flood, traffic, start) = flood(MB);
        assert_eq!(flood.report().validity, Validity::NotYet);
        traffic.record(&yes(ENOUGH), after(start, seconds));
        traffic.record(b"flood-42\r\n", after(start, seconds));
        // The window may look much later.
        flood.tick(MB, after(start, 70.));
        let report = flood.report();
        assert!(report.control_line);
        assert_eq!(report.validity, validity, "{seconds}");
    }
}

#[test]
fn a_control_line_without_the_flood_is_not_valid() {
    let other = |bytes: usize| b"another program\r\n".repeat(bytes / 17);
    let flood_bytes = 3 * ENOUGH;
    for (name, output, validity) in [
        ("nothing", Vec::new(), Validity::NotTheFlood),
        ("one line less", yes(ENOUGH - 1), Validity::NotTheFlood),
        ("enough", yes(ENOUGH), Validity::Valid),
        ("only others", other(4 * flood_bytes), Validity::NotTheFlood),
        ("yy", b"yy\r\n".repeat(ENOUGH), Validity::NotTheFlood),
        ("my", b"my\r\n".repeat(ENOUGH), Validity::NotTheFlood),
        ("y y", b"y y\r\n".repeat(ENOUGH), Validity::NotTheFlood),
        (
            "a flood among more",
            [yes(ENOUGH), other(flood_bytes * 11 / 10)].concat(),
            Validity::NotTheFlood,
        ),
        (
            "a flood among less",
            [other(flood_bytes * 9 / 10), yes(ENOUGH)].concat(),
            Validity::Valid,
        ),
    ] {
        let (mut flood, traffic, start) = flood(MB);
        // The pieces cut lines in two.
        for piece in output.chunks(1000) {
            traffic.record(piece, after(start, 30.));
        }
        traffic.record(b"flood-42\r\n", after(start, 60.));
        flood.tick(MB, after(start, 61.));
        assert_eq!(flood.report().validity, validity, "{name}");
    }
}

#[test]
fn only_a_whole_control_line_counts() {
    for (output, counts) in [
        ("flood-42\r\n", true),
        ("flood-42\n", true),
        ("flood-420\r\n", false),
        ("flood-42 \r\n", false),
        ("xflood-42\r\n", false),
        ("flood-4flood-42\r\n", false),
        ("flood-420\r\nflood-42\r\n", true),
        ("flood-4\r\nflood-42\r\n", true),
        ("y\r\n^C\r\nflood-42\r\n", true),
        ("$ \rflood-42\r\n", true),
        // `timeout` may stop `yes` in the middle of a line.
        ("y\r\nyflood-42\r\n", true),
        ("yyflood-42\r\n", false),
        ("xyflood-42\r\n", false),
    ] {
        for cut in 0..=output.len() {
            let (_, traffic, start) = flood(0);
            let (first, second) = output.as_bytes().split_at(cut);
            traffic.record(first, start);
            traffic.record(second, start);
            let complete = traffic.counts().unwrap().complete;
            assert_eq!(complete, counts, "{output:?} cut at {cut}");
        }
    }
}

#[test]
fn an_old_control_line_does_not_count() {
    let (mut first, traffic, start) = flood(MB);
    traffic.record(b"flood-42\r\n", after(start, 1.));
    first.tick(MB, after(start, 1.));
    let mut second = Flood::start(7, traffic.clone(), MB, after(start, 2.));
    second.tick(MB, after(start, 3.));
    assert!(second.is_running());
    assert!(first.report().control_line && !second.report().control_line);
}

#[test]
fn report_has_every_number() {
    let mut report = Report {
        build: "0.1.0 (0123456)".into(),
        system: "Windows 10.0.1".into(),
        scale: 1.5,
        grid: GridSize::new(120, 30),
        connected: vec![
            (10_000, GridSize::new(120, 30)),
            (9_000, GridSize::new(80, 30)),
        ],
        private_bytes: Some(300 * MB),
        taskbar: Taskbar {
            waiting: 4,
            told: Told {
                count: 4,
                outcome: Outcome::Shown,
                calls: 3,
            },
            new_buttons: 1,
        },
        notified: Notified {
            asked: 3,
            clicks: 1,
            permission: Permission::OffForProgram,
        },
        flood: Some(FloodReport {
            validity: Validity::Valid,
            running: false,
            seconds: 61,
            memory_before: 100 * MB,
            memory_max: 130 * MB,
            memory_after: Some(105 * MB),
            bytes: 2048 * MB,
            longest_pause: Duration::from_millis(250),
            control_line: true,
        }),
    };
    let expected = "Build: 0.1.0 (0123456)\n\
         System: Windows 10.0.1\n\
         Display scale: 150%\n\
         Grid: 120 x 30\n\
         Connected tabs: 2\n\
         Shortest scrollback (lines): 9000\n\
         Narrowest terminal (columns): 80\n\
         Widest terminal (columns): 120\n\
         Private Bytes now: 300.0 MB\n\
         Taskbar number: waiting agents 4; last set to 4, accepted; calls 3; new buttons 1\n\
         Notifications: asked Windows to show 3; clicks 1; Windows says disabled for this program\n\
         Last flood: ended after 61 s\n\
         Flood valid: yes\n\
         Private Bytes before the flood: 100.0 MB\n\
         Highest Private Bytes during the flood: 130.0 MB\n\
         Private Bytes after the flood: 105.0 MB\n\
         Output processed: 2048.0 MB\n\
         Longest pause in the output: 0.25 s\n\
         Control line arrived: yes\n";
    assert_eq!(report.to_string(), expected);

    for (validity, text) in [
        (Validity::NotYet, "not yet"),
        (
            Validity::NoControlLine,
            "no, repeat it: the control line did",
        ),
        (Validity::TooShort, "no, repeat it: the control line came"),
        (Validity::NotTheFlood, "no, repeat it: most of the output"),
    ] {
        report.flood.as_mut().unwrap().validity = validity;
        let report = report.to_string();
        assert!(
            report.contains(&format!("\nFlood valid: {text}")),
            "{report}"
        );
    }

    report.connected.clear();
    report.flood = None;
    let empty = report.to_string();
    assert!(empty.contains("Shortest scrollback (lines): none"));
    assert!(empty.ends_with("Last flood: none\n"));
}
