//! What a good answer to a poll says.

use mrx_tmux::poll::{Found, Session, read};
use mrx_tmux::{SessionKey, Version};

use super::{KEY, N, OTHER, mark, marked};

/// A pane of the session `KEY` with this name.
pub fn pane(name: &str) -> String {
    pane_with("0", name)
}

fn pane_with(destroy_unattached: &str, name: &str) -> String {
    format!(
        "{N}<812{N}1798300000{N}$3{N}1798300100{N}1{N}@4{N}%5{N}{destroy_unattached}{N}{name}{N}>\n"
    )
}

/// The whole answer of a tmux that works.
pub fn answer(panes: &str, clients: &str) -> Vec<u8> {
    let (begin, end) = (marked("~BEGIN\n~Vtmux 3.4\n"), marked("~C0\n~Xoff\n~END\n"));
    let middle = format!("{panes}{N}P0\n{clients}");
    [begin, middle.into_bytes(), end].concat()
}

pub fn found(stdout: &[u8], stderr: &str) -> Found {
    read(&mark(), stdout, &super::marked(stderr)).unwrap()
}

fn only(found: Found) -> Session {
    assert_eq!(found.sessions.len(), 1);
    found.sessions.into_iter().next().unwrap()
}

#[test]
fn a_session_has_all_that_its_panes_say() {
    let panes = "~<812~1798300000~$3~1798300100~2~@4~%5~off~billing~>\n\
                 ~<812~1798300000~$3~1798300100~2~@4~%6~off~billing~>\n\
                 ~<812~1798300000~$3~1798300100~2~@7~%8~off~billing~>\n\
                 ~<812~1798300000~$0~1798300100~0~@0~%0~on~second~>\n\
                 ~<812~1798300000~$9~1798300050~0~@9~%9~off~first~>\n"
        .replace('~', N);
    let clients = "~[812~1798300000~900~$3~]\n~[812~1798300000~901~$3~]\n".replace('~', N);
    let noise = b"Welcome!\nMRX is not a mark\n".to_vec();
    let found = found(&[noise, answer(&panes, &clients)].concat(), "");

    assert_eq!(found.version, Version { major: 3, minor: 4 });
    assert_eq!(found.exit_unattached, Some(false));
    assert_eq!(found.clients, Some(vec![(900, 3), (901, 3)]));
    let session = |id, created, name: &str, attached, windows, destroy_unattached| Session {
        key: SessionKey { id, created, ..KEY },
        name: name.to_owned(),
        attached,
        windows,
        destroy_unattached,
    };
    let expected = [
        session(9, 1_798_300_050, "first", 0, 1, false),
        session(0, 1_798_300_100, "second", 0, 1, true),
        session(3, 1_798_300_100, "billing", 2, 2, false),
    ];
    assert!(found.sessions == expected);
}

#[test]
fn a_name_cannot_look_like_something_else() {
    let forged = pane("x").replace(N, OTHER);
    for name in [
        "a\tb",
        "a\nb",
        "MRX",
        ">",
        ">\nEND\n",
        "",
        "\u{202e}\u{1b}[2J☃",
        &forged,
    ] {
        assert_eq!(only(found(&answer(&pane(name), ""), "")).name, name);
    }
    // Not UTF-8, also right before the mark.
    let stdout = answer(&pane("aXbY"), "");
    let broken = |byte: &u8| match byte {
        b'Y' => 0xf0,
        b'b' => 0xff,
        other => *other,
    };
    let stdout: Vec<u8> = stdout.iter().map(broken).collect();
    assert_eq!(only(found(&stdout, "")).name, "aX\u{fffd}\u{fffd}");
}

#[test]
fn a_long_name_is_cut() {
    let session = only(found(&answer(&pane(&"щ".repeat(10_000)), ""), ""));
    assert_eq!(session.name, "щ".repeat(256));
}

#[test]
fn both_settings_come_as_numbers_and_as_words() {
    for (value, on) in [
        ("0", false),
        ("1", true),
        ("off", false),
        ("on", true),
        ("keep-last", true),
        ("keep-group", true),
    ] {
        let stdout = answer(&pane_with(value, "x"), "");
        let stdout = String::from_utf8(stdout).unwrap();
        let found = found(stdout.replace("Xoff", &format!("X{value}")).as_bytes(), "");
        assert_eq!(found.exit_unattached, Some(on), "{value}");
        assert_eq!(only(found).destroy_unattached, on, "{value}");
    }
}

#[test]
fn versions() {
    for (text, major, minor) in [
        ("3.0a", 3, 0),
        ("3.6a", 3, 6),
        ("3.10", 3, 10),
        ("next-3.9", 3, 9),
        // Without a number: as the oldest one.
        ("master", 3, 0),
        ("openbsd-7.8", 3, 0),
    ] {
        let stdout = String::from_utf8(answer(&pane("x"), "")).unwrap();
        let stdout = stdout.replace("tmux 3.4", &format!("tmux {text}"));
        let version = found(stdout.as_bytes(), "").version;
        assert_eq!(version, Version { major, minor }, "{text}");
    }
}

#[test]
fn clients_count_only_with_the_server_of_the_sessions() {
    let client = |server: &str| format!("{N}[{server}{N}900{N}$3{N}]\n");
    let same = client(&format!("812{N}1798300000"));
    let clients = |panes: &str, clients: &str| found(&answer(panes, clients), "").clients;
    assert_eq!(clients(&pane("x"), &same), Some(vec![(900, 3)]));
    assert_eq!(clients(&pane("x"), ""), Some(vec![]));

    let other_pid = client(&format!("813{N}1798300000"));
    let other_start = client(&format!("812{N}1798300001"));
    assert_eq!(clients(&pane("x"), &other_pid), None);
    assert_eq!(clients(&pane("x"), &other_start), None);
    // The sessions were read before tmux started.
    assert_eq!(clients("", &same), None);

    let failed = String::from_utf8(answer(&pane("x"), "")).unwrap();
    let failed = failed.replace(&format!("{N}C0"), &format!("{N}C1"));
    assert_eq!(found(failed.as_bytes(), "").clients, None);
}

#[test]
fn debug_shows_no_name() {
    let found = found(&answer(&pane("hunter2"), ""), "");
    let text = format!("{found:?} {:?}", found.sessions);
    assert!(!text.contains("hunter2"), "{text}");
}
