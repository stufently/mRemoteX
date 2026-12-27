//! Which line counts for which server.

use mrx_import::{NoteKind, SshConfigError};

use crate::sample::{error, login, names, read, servers};

#[test]
fn first_value_wins() {
    for (text, expected) in [
        (
            "Host web\n Port 2222\nHost *\n Port 22\n User all",
            "all@web:2222",
        ),
        (
            "Host *\n Port 22\nHost web\n Port 2222\n User own",
            "own@web:22",
        ),
        ("User top\nHost web\n User own", "top@web"),
        (
            "Host web\n HostName a.example\n HostName b.example",
            "a.example",
        ),
    ] {
        assert_eq!(login(&read(text), "web"), expected, "{text}");
    }
}

#[test]
fn negated_name_leaves_the_block() {
    let text = "Host web.example.com bad.example.com\n\
        Host *.example.com !bad.example.com\n User x";
    let contents = read(text);
    assert_eq!(login(&contents, "web.example.com"), "x@web.example.com");
    assert_eq!(login(&contents, "bad.example.com"), "bad.example.com");
}

#[test]
fn two_names_two_servers() {
    let contents = read("Host web db\n Port 7\nHost web\n User x");
    assert_eq!(servers(&contents), ["web", "db"]);
    assert_eq!(login(&contents, "web"), "x@web:7");
    assert_eq!(login(&contents, "db"), "db:7");
}

#[test]
fn stars_are_not_servers() {
    for text in ["Host * w?b !web\n User x", "", "User x", "Host web !web"] {
        assert!(read(text).import.nodes.is_empty(), "{text}");
    }
}

#[test]
fn lines_are_split_as_by_ssh() {
    for text in [
        "HOST web\nUSER x\npOrT 2222",
        "Host=web\nUser = x\nPort=2222",
        "# first\n\n  Host web # User no\r\n\tUser\t\"x\"\r\n Port '2222' # 1\r\n",
        "\u{feff}Host web\n User x\n Port 2222",
        "Host web\n User x\n Port 2222\n # \"never closed",
    ] {
        assert_eq!(login(&read(text), "web"), "x@web:2222", "{text}");
    }
}

#[test]
fn damage_has_a_line() {
    for text in [
        "Host web\n\n User \"x",
        "Host web\n\n ProxyCommand 'x",
        "Host web\n\n User x y",
        "Host web\n\n User",
        "Host web\nMatch user x\n User \"x",
    ] {
        let expected = SshConfigError::Damaged { line: 3 };
        assert_eq!(error(text), Some(expected), "{text}");
    }
    // As the first PowerShell writes it.
    let utf16: Vec<u8> = "\u{feff}Host web"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(error(utf16), Some(SshConfigError::Damaged { line: 1 }));
}

#[test]
fn address_can_have_the_name() {
    let text = "Host web\n HostName %h.%h.Example\nHost fe80--1\n HostName fe80::A%%EthernetA";
    let contents = read(text);
    assert_eq!(login(&contents, "web"), "web.web.example");
    assert_eq!(login(&contents, "fe80--1"), "fe80::A%EthernetA");
}

#[test]
fn server_without_a_good_address_is_skipped() {
    let long = format!("Host web\n HostName {}", "x".repeat(4097));
    for text in [
        "Host web\n HostName %n.example",
        "Host web\n HostName 'a b'",
        "Host web\n HostName a@b",
        &long,
    ] {
        let contents = read(&format!("{text}\nHost db"));
        assert_eq!(servers(&contents), ["db"], "{text}");
        assert_eq!(names(&contents, &NoteKind::BadAddress), ["web"], "{text}");
    }
    let latin1 = crate::sample::Home::new().read(b"Host web\n HostName \xE4.example\n# \xE4");
    assert_eq!(names(&latin1, &NoteKind::BadAddress), ["web"]);
}

#[test]
fn bad_port_is_22() {
    for port in ["0", "65536", "+22", "x"] {
        let contents = read(&format!("Host web\n Port {port}"));
        assert_eq!(login(&contents, "web"), "web:22", "{port}");
        assert_eq!(names(&contents, &NoteKind::BadPort), ["web"], "{port}");
    }
}

#[test]
fn user_can_have_parts() {
    let text = "Host web\n HostName x.example\n Port 7\n User %u-%h-%n-%p-%%-${APPDATA}";
    let expected = "tester-x.example-web-7-%-/data@x.example:7";
    assert_eq!(login(&read(text), "web"), expected);
}
