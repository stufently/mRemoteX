//! Which addresses may be opened. A server chooses them.

use mrx_term::WebAddress;

fn parsed(text: &str) -> Option<String> {
    Some(WebAddress::parse(text)?.as_str().to_owned())
}

#[test]
fn web_addresses_are_taken_as_a_browser_reads_them() {
    for (text, address) in [
        ("https://example.com", "https://example.com/"),
        ("HTTP://Example.COM/A", "http://example.com/A"),
        (
            "https://example.com:8443/a?b=c#d",
            "https://example.com:8443/a?b=c#d",
        ),
        ("http://[::1]:8080/", "http://[::1]:8080/"),
        ("https://example.com/a@b", "https://example.com/a@b"),
        ("https://example.com?a@b", "https://example.com/?a@b"),
        // Letters that look like others show what they are.
        ("https://b\u{430}nk.com/", "https://xn--bnk-6cd.com/"),
        ("https://example.com/Щ", "https://example.com/%D0%A9"),
        ("http://2130706433/", "http://127.0.0.1/"),
    ] {
        assert_eq!(parsed(text).as_deref(), Some(address), "{text}");
        assert_eq!(parsed(address).as_deref(), Some(address), "{text}");
    }
}

#[test]
fn everything_else_is_refused() {
    for text in [
        "",
        "example.com",
        // Other schemes, and paths that Windows would run.
        "file:///C:/Windows/System32/calc.exe",
        "file://server/share/a.exe",
        "C:\\Windows\\System32\\calc.exe",
        "\\\\server\\share\\a.exe",
        "calc.exe",
        "javascript:alert(1)",
        "ms-settings:about",
        "ssh://example.com",
        "xhttps://example.com",
        // No host, or not where one looks for it.
        "https:example.com",
        "https://",
        "https:///example.com",
        "https://?a",
        "https://#a",
        "https:\\\\example.com",
        "https://bank.com\\@evil.com",
        "https://bank.com%40evil.com",
        // Names and passwords.
        "https://bank.com@evil.com",
        "https://bank.com:443@evil.com/",
        "https://:pw@evil.com/",
        "https://@evil.com/",
        // What is not seen, or ends a text elsewhere.
        "ht\ttps://example.com",
        " https://example.com",
        "https://example.com ",
        "https://example.com/a b",
        "https://example.com/a\u{a0}b",
        "https://example.com/a\nb",
        "https://example.com/a\rb",
        "https://example.com/a\0b",
        "https://example.com/a\x7fb",
        "https://example.com/a\u{9b}b",
        "https://example.com/a\"b",
        "https://example.com/a'b",
        "https://example.com/a`b",
        "https://example.com/a\u{201d}b",
        "https://example.com/a<b",
        "https://example.com/a>b",
        "https://example.com/a\u{202a}b",
        "https://example.com/a\u{202d}b",
        "https://example.com/a\u{202e}b",
        "https://example.com/a\u{2066}b",
        "https://example.com/a\u{200b}b",
        "https://example.com/a\u{200e}b",
        "https://example.com/a\u{200f}b",
        "https://example.com/a\u{61c}b",
        "https://example.com/a\u{180e}b",
        "https://example.com/a\u{feff}b",
        "https://ex\u{ad}ample.com/",
        "https://example.com/a\u{e0041}b",
        "https://example.com/a\u{fffd}b",
    ] {
        assert_eq!(parsed(text), None, "{text:?}");
    }
}

#[test]
fn a_long_address_is_refused() {
    let start = "https://example.com/";
    let address = |len: usize| format!("{start}{}", "a".repeat(len - start.len()));
    assert_eq!(parsed(&address(2048)), Some(address(2048)));
    assert_eq!(parsed(&address(2049)), None);
    // The reading would make it short.
    assert_eq!(parsed(&format!("{start}{}", "a/../".repeat(500))), None);
    // Each of these letters has six characters in the address.
    let letters = |count: usize| format!("{start}{}", "Щ".repeat(count));
    assert_eq!(parsed(&letters(338)).unwrap().len(), 2048);
    assert_eq!(parsed(&letters(339)), None);
}
