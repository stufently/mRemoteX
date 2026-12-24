use super::*;

use mrx_term::GridSize;

const MB: u64 = 1024 * 1024;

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
    assert!(!traffic.counts().unwrap().is_complete());
}

#[test]
fn flood_measures_until_the_control_line() {
    let (mut flood, traffic, start) = flood(100 * MB);
    traffic.record(
        b"$ timeout 60 yes; test $? -eq 124 && echo flood-$((40+2))\r\n",
        after(start, 0.1),
    );
    traffic.record(&b"y\r\n".repeat(1000), after(start, 0.2));
    flood.tick(130 * MB, after(start, 1.));
    traffic.record(&b"y\r\n".repeat(1000), after(start, 2.7));
    flood.tick(110 * MB, after(start, 3.));
    assert!(flood.is_running());

    // The control line is cut into two packets.
    traffic.record(&b"y\r\n".repeat(1000), after(start, 60.));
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
    assert_eq!(report.bytes, 59 + 9000 + 9 + 6);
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
        traffic.record(b"y\r\nflood-42\r\n", after(start, seconds));
        // The window may look much later.
        flood.tick(MB, after(start, 70.));
        let report = flood.report();
        assert!(report.control_line);
        assert_eq!(report.validity, validity, "{seconds}");
    }
}

#[test]
fn control_line_after_a_broken_start_of_itself_counts() {
    let (_, traffic, start) = flood(0);
    traffic.record(b"flood-4flood-42", start);
    assert!(traffic.counts().unwrap().is_complete());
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
        build: "0123456".into(),
        system: "Windows 10.0.1".into(),
        scale: 1.5,
        grid: GridSize::new(120, 30),
        connected: vec![
            (10_000, GridSize::new(120, 30)),
            (9_000, GridSize::new(80, 30)),
        ],
        private_bytes: Some(300 * MB),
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
    let expected = format!(
        "mRemoteX version: {}\n\
         Build: 0123456\n\
         System: Windows 10.0.1\n\
         Display scale: 150%\n\
         Grid: 120 x 30\n\
         Connected tabs: 2\n\
         Shortest scrollback (lines): 9000\n\
         Narrowest terminal (columns): 80\n\
         Widest terminal (columns): 120\n\
         Private Bytes now: 300.0 MB\n\
         Last flood: ended after 61 s\n\
         Flood valid: yes\n\
         Private Bytes before the flood: 100.0 MB\n\
         Highest Private Bytes during the flood: 130.0 MB\n\
         Private Bytes after the flood: 105.0 MB\n\
         Output processed: 2048.0 MB\n\
         Longest pause in the output: 0.25 s\n\
         Control line arrived: yes\n",
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(report.to_string(), expected);

    for (validity, text) in [
        (Validity::NotYet, "not yet"),
        (
            Validity::NoControlLine,
            "no, repeat it: the control line did",
        ),
        (Validity::TooShort, "no, repeat it: the control line came"),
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
