//! What a good answer to a poll says.

use mrx_tmux::poll::{ClientFound, Found, PaneFound, Place, Session, read};
use mrx_tmux::{SessionKey, Version};

use super::{KEY, N, OTHER, mark, marked};

/// A pane of the session `KEY` with this name.
pub fn pane(name: &str) -> String {
    pane_with("0", name)
}

fn pane_with(destroy_unattached: &str, name: &str) -> String {
    pane_in(destroy_unattached, name, "sh")
}

fn pane_in(destroy_unattached: &str, name: &str, window: &str) -> String {
    format!(
        "{N}<812{N}1798300000{N}$3{N}1798300100{N}1{N}@4{N}%5{N}0{N}/dev/pts/5{N}bash{N}{N}{N}{N}{N}{destroy_unattached}{N}{name}{N}1{N}0{N}{window}{N}>\n"
    )
}

/// The whole answer of a tmux that works.
pub fn answer(panes: &str, clients: &str) -> Vec<u8> {
    let (begin, end) = (
        marked("~BEGIN\n~Vtmux 3.4\n"),
        marked("~C0\n~Xoff\n~T1798300200\n~END\n"),
    );
    let middle = format!("{panes}{N}P0\n{clients}");
    [begin, middle.into_bytes(), end].concat()
}

pub fn found(stdout: &[u8], stderr: &str) -> Found {
    read(&mark(), stdout, &super::marked(stderr)).unwrap()
}

/// A window and its pane without an agent, and where a person sees it.
fn shell((window, pane, place): (u32, u32, (u32, &str, u32))) -> PaneFound {
    PaneFound {
        window,
        pane,
        place: Place {
            window: place.0,
            name: place.1.to_owned(),
            pane: place.2,
        },
        agent: None,
        raw: None,
    }
}

pub fn only(found: Found) -> Session {
    assert_eq!(found.sessions.len(), 1);
    found.sessions.into_iter().next().unwrap()
}

#[test]
fn a_session_has_all_that_its_panes_say() {
    let panes = "~<812~1798300000~$3~1798300100~2~@4~%5~0~/dev/pts/5~bash~~~~~off~billing~1~0~sh~>\n\
                 ~<812~1798300000~$3~1798300100~2~@4~%6~0~/dev/pts/6~bash~~~~~off~billing~1~1~sh~>\n\
                 ~<812~1798300000~$3~1798300100~2~@7~%8~0~/dev/pts/8~bash~~~~~off~billing~2~0~vi~>\n\
                 ~<812~1798300000~$0~1798300100~0~@0~%0~0~/dev/pts/0~bash~~~~~on~second~0~0~sh~>\n\
                 ~<812~1798300000~$9~1798300050~0~@9~%9~0~/dev/pts/9~bash~~~~~off~first~0~0~sh~>\n"
        .replace('~', N);
    let clients =
        "~[812~1798300000~900~$3~@4~%6~]\n~[812~1798300000~901~$9~@9~%9~]\n".replace('~', N);
    let noise = b"Welcome!\nMRX is not a mark\n".to_vec();
    let found = found(&[noise, answer(&panes, &clients)].concat(), "");

    assert_eq!(found.version, Version { major: 3, minor: 4 });
    assert_eq!(found.exit_unattached, Some(false));
    assert_eq!(found.server_now, 1_798_300_200);
    let client = |pid, session, window, pane| ClientFound {
        pid,
        session,
        window,
        pane,
    };
    let clients = vec![client(900, 3, 4, 6), client(901, 9, 9, 9)];
    assert_eq!(found.clients, Some(clients));
    let session =
        |id, created, name: &str, attached, panes: &[(u32, u32, (u32, &str, u32))], destroy| {
            Session {
                key: SessionKey { id, created, ..KEY },
                name: name.to_owned(),
                attached,
                windows: if id == 3 { 2 } else { 1 },
                destroy_unattached: destroy,
                panes: panes.iter().copied().map(shell).collect(),
            }
        };
    let expected = [
        session(9, 1_798_300_050, "first", 0, &[(9, 9, (0, "sh", 0))], false),
        session(0, 1_798_300_100, "second", 0, &[(0, 0, (0, "sh", 0))], true),
        session(
            3,
            1_798_300_100,
            "billing",
            2,
            &[
                (4, 5, (1, "sh", 0)),
                (4, 6, (1, "sh", 1)),
                (7, 8, (2, "vi", 0)),
            ],
            false,
        ),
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
        let expected: String = name.chars().take(256).collect();
        assert_eq!(only(found(&answer(&pane(name), ""), "")).name, expected);
        // Nor can the name of a window.
        let session = only(found(&answer(&pane_in("0", "x", name), ""), ""));
        assert_eq!(session.panes[0].place.name, expected);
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
    let client = |server: &str| format!("{N}[{server}{N}900{N}$3{N}@4{N}%5{N}]\n");
    let same = client(&format!("812{N}1798300000"));
    let clients = |panes: &str, clients: &str| found(&answer(panes, clients), "").clients;
    assert_eq!(clients(&pane("x"), &same).unwrap().len(), 1);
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

/// Some `date` does not know `+%s`. That is no reason to lose the sessions.
#[test]
fn a_server_without_a_time_still_has_its_sessions() {
    for time in ["", "%s", "Wed"] {
        let stdout = String::from_utf8(answer(&pane("x"), "")).unwrap();
        let stdout = stdout.replace("T1798300200", &format!("T{time}"));
        let found = found(stdout.as_bytes(), "");
        assert_eq!((found.server_now, found.sessions.len()), (0, 1), "{time}");
    }
}

#[test]
fn debug_shows_no_name() {
    let found = found(&answer(&pane_in("0", "hunter2", "hunter2"), ""), "");
    let text = format!(
        "{found:?} {:?} {:?}",
        found.sessions, found.sessions[0].panes
    );
    assert!(!text.contains("hunter2"), "{text}");
}
