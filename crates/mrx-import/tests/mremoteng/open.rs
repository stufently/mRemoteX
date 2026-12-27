//! Files that are damaged, foreign, encrypted or too big.

use mrx_import::{ConfCons, NoteKind, OpenError, Protection};

use crate::check::{noted, read, read_bytes};
use crate::sample::{PLAIN, folder, ssh, xml, xml_of, xml_with};

fn error(bytes: &[u8]) -> OpenError {
    let file = ConfCons::open(bytes);
    let error = file.and_then(|file| file.contents(None)).err().unwrap();
    // Neither text quotes the file.
    for text in [format!("{error}"), format!("{error:?}")] {
        assert!(!text.contains("hunter2"), "{text}");
    }
    error
}

fn utf16(text: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let units = "\u{feff}".encode_utf16().chain(text.encode_utf16());
    units.flat_map(bytes).collect()
}

#[test]
fn every_byte_order_mark_is_read() {
    let text = xml(&[ssh("Сервер-😀")]);
    let mut utf8 = b"\xEF\xBB\xBF".to_vec();
    utf8.extend(text.bytes());
    let files = [
        text.clone().into_bytes(),
        utf8,
        utf16(&text, u16::to_le_bytes),
        utf16(&text, u16::to_be_bytes),
    ];
    for file in files {
        let contents = read_bytes(&file);
        assert!(contents.import.nodes[0].name == "Сервер-😀");
    }
}

#[test]
fn bad_letters_have_a_place() {
    let mut half = utf16("<a>\n<b", u16::to_le_bytes);
    half.extend([0x00, 0xD8, 0x41, 0x00]);
    assert_eq!(error(&half), OpenError::Damaged { line: 2, column: 3 });
    let mut odd = utf16("<a>", u16::to_le_bytes);
    odd.push(0);
    assert_eq!(error(&odd), OpenError::Damaged { line: 1, column: 4 });
    let bad = b"<a>\n\xD0\x96\xFF";
    assert_eq!(error(bad), OpenError::Damaged { line: 2, column: 2 });
}

#[test]
fn big_file_is_refused() {
    let limit = 32 * 1024 * 1024;
    let mut file = xml(&[ssh("web")]).into_bytes();
    file.resize(limit, b' ');
    assert!(ConfCons::open(&file).is_ok());
    file.push(b' ');
    assert_eq!(error(&file), OpenError::TooBig);
    // Three bytes each as UTF-8.
    let wide = "\u{4e00}".repeat(limit / 3 + 1);
    assert_eq!(error(&utf16(&wide, u16::to_le_bytes)), OpenError::TooBig);
}

#[test]
fn dtd_is_refused() {
    let file = "<!DOCTYPE a [<!ENTITY hunter2 \"hunter2\">]><Connections ConfVersion=\"2.9\"/>";
    assert!(matches!(error(file.as_bytes()), OpenError::Damaged { .. }));
}

#[test]
fn cut_file_tells_the_line() {
    let whole = xml(&[ssh("hunter2").with("Username", "hunter2"), ssh("b")]);
    let cut = &whole[..whole.find("id-b").unwrap()];
    let lines = u32::try_from(cut.lines().count()).unwrap();
    let OpenError::Damaged { line, .. } = error(cut.as_bytes()) else {
        panic!("not damaged");
    };
    assert_eq!(line, lines);
    // Nothing but the last tag is missing.
    let open = whole.replace("</mrng:Connections>", "");
    let lines = u32::try_from(open.matches('\n').count()).unwrap() + 1;
    let column = 1;
    let line = lines;
    assert_eq!(error(open.as_bytes()), OpenError::Damaged { line, column });
}

#[test]
fn errors_of_the_parser_do_not_quote_the_file() {
    for damage in [
        "<hunter2></b>",
        "<Node hunter2=\"\" hunter2=\"\"/>",
        "<hunter2:Node/>",
        "&hunter2;",
        "<Node Name=\"&hunter2;\"/>",
    ] {
        let file = xml_with("2.9", PLAIN, damage);
        assert!(matches!(error(file.as_bytes()), OpenError::Damaged { .. }));
    }
}

#[test]
fn other_files_are_not_taken() {
    let other = [
        "",
        "hello, this is a letter",
        "<a/>",
        "<Connections/>",
        "<Connections ConfVersion=\"new\"/>",
        "<Connections ConfVersion=\"NaN\"/>",
        "<Connections ConfVersion=\"-2.9\"/>",
        "<Connections ConfVersion=\"2.9.1\"/>",
    ];
    for file in other {
        assert_eq!(error(file.as_bytes()), OpenError::NotConfCons, "{file}");
    }
}

fn encryption(engine: &str, mode: &str, iterations: &str, full: bool) -> String {
    format!(
        "EncryptionEngine=\"{engine}\" BlockCipherMode=\"{mode}\" \
        KdfIterations=\"{iterations}\" FullFileEncryption=\"{full}\" \
        Protected=\"{}\"",
        "A".repeat(84)
    )
}

#[test]
fn unknown_encryption_leaves_the_passwords() {
    let node = "<Node Name=\"web\" Type=\"Connection\" Protocol=\"SSH2\" Port=\"22\" \
        Hostname=\"192.0.2.1\" Password=\"AAAA\"/>";
    let cases = [
        ("2.5", "AES", "GCM", "1000", false),
        ("2.6", "AES", "GCM", "999", false),
        ("2.6", "AES", "GCM", "1000001", false),
        ("2.6", "AES", "GCM", "many", false),
        ("2.6", "Twofish", "GCM", "1000", false),
        ("2.6", "Serpent", "GCM", "1000", false),
        ("2.6", "AES", "CCM", "1000", false),
        ("2.6", "AES", "EAX", "1000", false),
        ("2.6", "AES", "GCM", "1000", true),
        ("2.9", "AES", "GCM", "1000000", true),
    ];
    for (version, engine, mode, iterations, is_readable) in cases {
        let root = encryption(engine, mode, iterations, false);
        let xml = xml_with(version, &root, node);
        let protection = ConfCons::open(xml.as_bytes()).ok().unwrap().protection();
        assert_eq!(protection == Protection::Unreadable, !is_readable);
        let contents = read(&xml);
        assert_eq!(contents.passwords.len(), usize::from(is_readable));
        let names = noted(&contents, NoteKind::PasswordsUnreadable);
        assert_eq!(names, (!is_readable).then(|| vec!["web"]));

        let root = encryption(engine, mode, iterations, true);
        let expected = if is_readable {
            OpenError::NeedsPassword
        } else {
            OpenError::EncryptedOtherwise
        };
        let file = xml_with(version, &root, "AAAA");
        assert_eq!(error(file.as_bytes()), expected);
    }
}

#[test]
fn old_file_is_encrypted_without_xml() {
    let error = error(b"QUJDREVGR0hJSktMTU5PUA==\r\n");
    assert_eq!(error, OpenError::EncryptedOtherwise);
}

#[test]
fn newer_version_is_read_with_a_note() {
    let items = [folder("a", vec![ssh("web")])];
    for (version, is_newer) in [
        ("2.6", false),
        ("2,9", false),
        ("2.9", false),
        ("3.0", true),
        ("2.10", true),
        ("2,10", true),
        ("3", true),
    ] {
        let contents = read(&xml_of(version, &items));
        assert_eq!(contents.import.nodes.len(), 2);
        let note = noted(&contents, NoteKind::NewerVersion);
        assert_eq!(note, is_newer.then(Vec::new));
    }
}
