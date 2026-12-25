use mrx_core::{Address, AddressError, parse_address};

fn address(user: Option<&str>, host: &str, port: u16) -> Result<Address, AddressError> {
    Ok(Address {
        user: user.map(str::to_owned),
        host: host.to_owned(),
        port,
    })
}

#[test]
fn addresses() {
    for (text, expected) in [
        ("web", address(None, "web", 22)),
        ("root@web", address(Some("root"), "web", 22)),
        ("web:2222", address(None, "web", 2222)),
        (" root@web:2222 ", address(Some("root"), "web", 2222)),
        ("me@corp@web", address(Some("me@corp"), "web", 22)),
        ("сервер.рф", address(None, "сервер.рф", 22)),
        ("[::1]:22", address(None, "::1", 22)),
        ("[::1]", address(None, "::1", 22)),
        ("::1", address(None, "::1", 22)),
        (
            "root@[fe80::1%eth0]:23",
            address(Some("root"), "fe80::1%eth0", 23),
        ),
        ("", Err(AddressError::BadHost)),
        ("root@", Err(AddressError::BadHost)),
        (":22", Err(AddressError::BadHost)),
        ("we b", Err(AddressError::BadHost)),
        ("we\u{7}b", Err(AddressError::BadHost)),
        ("web/x", Err(AddressError::BadHost)),
        ("a:b:c", Err(AddressError::BadHost)),
        ("[web]:22", Err(AddressError::BadHost)),
        ("[::1", Err(AddressError::BadHost)),
        ("[::1]x", Err(AddressError::BadHost)),
        ("fe80::1%", Err(AddressError::BadHost)),
        ("@web", Err(AddressError::BadUser)),
        ("ro ot@web", Err(AddressError::BadUser)),
        ("ro\u{7}ot@web", Err(AddressError::BadUser)),
        ("web:", Err(AddressError::BadPort)),
        ("web:0", Err(AddressError::BadPort)),
        ("web:+22", Err(AddressError::BadPort)),
        ("web:65536", Err(AddressError::BadPort)),
        ("[::1]:", Err(AddressError::BadPort)),
    ] {
        assert_eq!(parse_address(text), expected, "{text:?}");
    }
}
