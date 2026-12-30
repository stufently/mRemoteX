use mrx_agent::program::parse;
use mrx_agent::{Reason, Status};

use super::base64;

/// Path, status, name and message. `Report` has no `Debug`.
type Parts = (
    Option<String>,
    Option<Status>,
    Option<String>,
    Option<String>,
);

fn read(report: &str) -> Option<Parts> {
    let report = parse(report.as_bytes())?;
    Some((report.id, report.status, report.app, report.message))
}

fn status(report: &str) -> Option<Option<Status>> {
    read(report).map(|(_, status, ..)| status)
}

fn is_good(report: &str) -> bool {
    read(report).is_some()
}

#[test]
fn the_order_of_the_pairs_does_not_matter() {
    let message = format!("msg={}", base64("touch файл"));
    let pairs = ["state=blocked", "kind=permission", "app=codex", &message];
    let expected = (
        None,
        Some(Status::NeedsInput(Some(Reason::Permission))),
        Some("codex".to_owned()),
        Some("touch файл".to_owned()),
    );
    for turn in 0..pairs.len() {
        let mut pairs = pairs;
        pairs.rotate_left(turn);
        assert!(read(&pairs.join(":")).as_ref() == Some(&expected), "{turn}");
        pairs.reverse();
        assert!(read(&pairs.join(":")).as_ref() == Some(&expected), "{turn}");
    }
}

#[test]
fn each_state_has_its_status() {
    let asks = |reason| Some(Some(Status::NeedsInput(reason)));
    let rows = [
        ("state=idle", Some(Some(Status::Idle))),
        ("state=working", Some(Some(Status::Working))),
        ("state=done", Some(Some(Status::Done))),
        ("state=error", Some(Some(Status::Error))),
        ("state=clear", Some(None)),
        ("state=blocked", asks(None)),
        ("state=blocked:kind=question", asks(Some(Reason::Question))),
        ("state=blocked:kind=auth", asks(Some(Reason::Auth))),
        ("state=blocked:kind=coffee", asks(None)),
        ("state=done:kind=auth", Some(Some(Status::Done))),
        // The last one of a key counts.
        ("state=idle:state=done", Some(Some(Status::Done))),
        ("state=done:state=sleeping", None),
        ("state=sleeping", None),
        ("state=Idle", None),
        ("state=", None),
        ("app=codex", None),
        ("", None),
    ];
    for (report, expected) in rows {
        assert_eq!(status(report), expected, "{report}");
    }
}

#[test]
fn a_broken_pair_is_left_out() {
    for pair in [
        "app",
        "=x",
        "APP=x",
        "a1=x",
        "app=a b",
        "app=я",
        "app=a\0b",
        "msg=a;b",
        "state=wor\nking",
        "new=1",
        "progress=many",
        " ",
    ] {
        let report = format!("state=done:app=codex:{pair}");
        let (_, status, app, message) = read(&report).unwrap();
        assert_eq!(status, Some(Status::Done), "{pair:?}");
        assert_eq!(app.as_deref(), Some("codex"), "{pair:?}");
        assert_eq!(message, None, "{pair:?}");
    }
    let (_, status, app, _) = read(" state = idle : app = codex ").unwrap();
    assert_eq!(
        (status, app.as_deref()),
        (Some(Status::Idle), Some("codex"))
    );
    // The value has only good letters, but it is no name.
    assert_eq!(read("state=idle:app=a/b").unwrap().2, None);
}

/// Each limit, met and missed by one byte.
#[test]
fn a_report_above_a_limit_does_not_count() {
    let path = |levels: usize| ["a"; 9][..levels].join("/");
    let level = "l".repeat(32);
    // 32 letters and `/`, three times, and 29 letters: 128.
    let long = format!("{level}/{level}/{level}/{}", "l".repeat(29));
    let rows = [
        // With the ESC, the number and one byte for the end, 4096.
        ("everything", "x=", "y".repeat(4075)),
        ("message", "msg=", base64(&"m".repeat(2048))),
        ("title", "title=", base64(&"t".repeat(192))),
        ("name", "app=", "a".repeat(32)),
        ("level", "id=", level.clone()),
        ("path", "id=", long),
    ];
    for (what, key, value) in rows {
        assert!(is_good(&format!("state=idle:{key}{value}")), "{what}");
        let more = match what {
            "message" => base64(&"m".repeat(2049)),
            "title" => base64(&"t".repeat(193)),
            _ => format!("{value}z"),
        };
        assert!(!is_good(&format!("state=idle:{key}{more}")), "{what}");
    }
    assert!(is_good(&format!("state=idle:id={}", path(8))));
    assert!(!is_good(&format!("state=idle:id={}", path(9))));
    assert!(is_good(&format!("state=idle:{}=x", "k".repeat(16))));
    assert!(!is_good(&format!("state=idle:{}=x", "k".repeat(17))));
}

#[test]
fn a_broken_text_spoils_the_report() {
    for key in ["msg", "title"] {
        let good = |value: &str| is_good(&format!("state=working:{key}={value}"));
        for text in ["", "a", "ab", "abc", "\u{202e}я 🙂"] {
            assert!(good(&base64(text)), "{key} {text:?}");
            assert!(good(base64(text).trim_end_matches('=')), "{key} {text:?}");
        }
        for text in ["a\n", "\t", "\u{1b}[2J", "\0", "\u{7f}", "\u{9b}"] {
            assert!(!good(&base64(text)), "{key} {text:?}");
        }
        // Not base64, cut, with an end in the middle, not UTF-8.
        for value in ["_", "A", "YQ==YQ==", "YQ=a", "/w=="] {
            assert!(!good(value), "{key} {value}");
        }
    }
    let empty = read("state=done:msg=").unwrap();
    assert_eq!(empty.3, None);
}

/// It would change the status of the program itself.
#[test]
fn a_report_with_a_wrong_path_is_not_about_the_program() {
    for id in [
        "id", "id=", "id=/", "id=/a", "id=a/", "id=a//b", "id=a b", "id=я", "id=a=b", "id=a,b",
    ] {
        for state in ["done", "clear"] {
            assert!(!is_good(&format!("state={state}:{id}")), "{state} {id}");
        }
    }
    let (id, status, ..) = read("state=blocked:kind=permission:id=startup/trust").unwrap();
    assert_eq!(id.as_deref(), Some("startup/trust"));
    assert_eq!(status, Some(Status::NeedsInput(Some(Reason::Permission))));
}

/// A server can keep a tab open for days, and nobody frees what is not used.
#[test]
fn no_spare_room_stays() {
    let report = format!(
        "state=done:app=codex:id=a/b:msg={}",
        base64(&"m".repeat(100))
    );
    let report = parse(report.as_bytes()).unwrap();
    for text in [report.id, report.app, report.message] {
        let text = text.unwrap();
        assert_eq!(text.capacity(), text.len());
    }
}
