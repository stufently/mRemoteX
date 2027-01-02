//! Addresses without `https://`.

use super::*;

#[test]
fn a_name_with_a_known_end_and_a_path_is_a_link() {
    for (line, expected) in [
        ("see github.com/owner/repo.", Some("github.com/owner/repo")),
        ("(www.example.com)", Some("www.example.com/")),
        ("www.example.com. Next", Some("www.example.com/")),
        (
            "docs.example.io:8080/a?b=1",
            Some("docs.example.io:8080/a?b=1"),
        ),
        ("WWW.EXAMPLE.COM", Some("www.example.com/")),
        ("GITHUB.COM/user", Some("github.com/user")),
        // The one that begins first, whatever is in it.
        (
            "github.com/a?u=https://b.example/",
            Some("github.com/a?u=https://b.example/"),
        ),
        // Names of files, and what is no address by itself.
        ("main.rs", None),
        ("src/main.rs", None),
        ("main.rs/a", None),
        ("deploy.sh/a", None),
        ("example.com", None),
        ("example.com/", None),
        ("www.example", None),
        ("e.g./i.e.", None),
        ("/etc/nginx/example.com/a", None),
        ("git@github.com:owner/repo", None),
        ("me@example.com/a", None),
    ] {
        let t = term(80, 2, line);
        let found = (0..80).find_map(|col| t.link_at(0, col));
        let address = found.as_ref().map(|link| link.address.as_str());
        let expected = expected.map(|rest| format!("https://{rest}"));
        assert_eq!(address, expected.as_deref(), "{line}");
        assert!(
            found.is_none_or(|link| is_doubtful(&link, Some(Doubt::NoScheme))),
            "{line}"
        );
    }
}

/// What is missing matters more than what was added.
#[test]
fn a_doubt_about_the_rest_of_the_address_comes_first() {
    for (line, doubt) in [
        ("github.com/owner/re", Doubt::MayBeCut),
        ("github.com/owner/re\r\nb/c1", Doubt::Joined),
    ] {
        let found = term(19, 3, line).link_at(0, 0).unwrap();
        assert!(is_doubtful(&found, Some(doubt)), "{line}");
    }
}

#[test]
fn it_ends_at_a_bracket_and_another_address_can_follow() {
    let t = term(80, 2, "[github.com/owner/repo](https://example.org/)");
    for (col, expected) in [
        (
            1,
            Some(("https://github.com/owner/repo", Some(Doubt::NoScheme))),
        ),
        (
            21,
            Some(("https://github.com/owner/repo", Some(Doubt::NoScheme))),
        ),
        (22, None),
        (23, None),
        (24, Some(("https://example.org/", None))),
    ] {
        let found = t.link_at(0, col);
        let found = found
            .as_ref()
            .map(|link| (link.address.as_str(), link.doubt));
        assert_eq!(found, expected, "{col}");
    }
}
