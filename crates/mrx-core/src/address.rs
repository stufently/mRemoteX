//! Names and addresses as people type them.

use std::net::Ipv6Addr;

use crate::props::DEFAULT_PORT;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Address {
    pub user: Option<String>,
    /// IPv6 without brackets.
    pub host: String,
    /// 22 if the text has none.
    pub port: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum AddressError {
    #[error("the user name is not valid")]
    BadUser,
    #[error("the host is not valid")]
    BadHost,
    #[error("the port is not a number from 1 to 65535")]
    BadPort,
}

/// Reads `user@host:port`. The user and the port can be missing. IPv6 with a port needs
/// brackets: `[::1]:22`. The user is everything before the last `@`.
pub fn parse_address(text: &str) -> Result<Address, AddressError> {
    let text = text.trim();
    let (user, rest) = match text.rsplit_once('@') {
        Some((user, rest)) => (Some(user), rest),
        None => (None, text),
    };
    if user.is_some_and(|user| user.is_empty() || has_gaps(user)) {
        return Err(AddressError::BadUser);
    }
    let (host, port) = split_port(rest);
    Ok(Address {
        user: user.map(str::to_owned),
        host: clean_host(host).ok_or(AddressError::BadHost)?,
        port: match port {
            Some(port) => parse_port(port).ok_or(AddressError::BadPort)?,
            None => DEFAULT_PORT,
        },
    })
}

fn split_port(text: &str) -> (&str, Option<&str>) {
    // The colons of an address in brackets are not in front of a port.
    let after_brackets = text.rfind(']').map_or(0, |end| end + 1);
    match text[after_brackets..].find(':') {
        // Several colons without brackets: IPv6 without a port.
        Some(_) if after_brackets == 0 && text.matches(':').count() > 1 => (text, None),
        Some(colon) => {
            let colon = after_brackets + colon;
            (&text[..colon], Some(&text[colon + 1..]))
        }
        None => (text, None),
    }
}

fn parse_port(text: &str) -> Option<u16> {
    // `parse` alone would also take "+22".
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|&port| digits && port != 0)
}

/// The host as it is kept: without spaces around it and brackets. None: not a host.
pub(crate) fn clean_host(text: &str) -> Option<String> {
    let text = text.trim();
    let bare = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    let host = bare.unwrap_or(text);
    let valid = if bare.is_some() || host.contains(':') {
        is_ipv6(host)
    } else {
        !host.is_empty() && !host.contains(['@', '/', '[', ']'])
    };
    (valid && !has_gaps(host)).then(|| host.to_owned())
}

/// With an optional zone: `fe80::1%eth0`.
fn is_ipv6(text: &str) -> bool {
    let (address, zone) = text.split_once('%').unwrap_or((text, "0"));
    address.parse::<Ipv6Addr>().is_ok() && !zone.is_empty()
}

fn has_gaps(text: &str) -> bool {
    text.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// The name as it is kept: control characters, such as the line break of a paste,
/// become spaces. None: nothing is left.
pub(crate) fn clean_name(text: &str) -> Option<String> {
    let text = text.replace(char::is_control, " ");
    let name = text.trim();
    (!name.is_empty()).then(|| name.to_owned())
}
