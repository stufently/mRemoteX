//! Names and addresses as people type them.

use std::net::Ipv6Addr;

use crate::props::DEFAULT_PORT;
use crate::tree::MAX_TEXT_BYTES;

#[derive(Clone, PartialEq, Eq)]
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
/// A user with a colon is refused: `user:password@host` would put a password where it is
/// shown and saved. Blanks are allowed only around the whole text.
pub fn parse_address(text: &str) -> Result<Address, AddressError> {
    let text = text.trim_matches(is_gap);
    let (user, rest) = match text.rsplit_once('@') {
        Some((user, rest)) => (Some(user), rest),
        None => (None, text),
    };
    if user.is_some_and(|user| user.is_empty() || user.contains(':') || has_gaps(user)) {
        return Err(AddressError::BadUser);
    }
    let (host, port) = split_port(rest);
    Ok(Address {
        user: user.map(str::to_owned),
        host: exact_host(host).ok_or(AddressError::BadHost)?,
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

/// The host as it is kept: without blanks around it and brackets. None: not a host.
pub fn clean_host(text: &str) -> Option<String> {
    exact_host(text.trim_matches(is_gap))
}

fn exact_host(text: &str) -> Option<String> {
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
    let in_zone = |c: char| c.is_ascii_alphanumeric() || "._-~".contains(c);
    address.parse::<Ipv6Addr>().is_ok() && !zone.is_empty() && zone.chars().all(in_zone)
}

fn has_gaps(text: &str) -> bool {
    text.contains(is_gap)
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || c.is_control()
}

/// The host in one spelling, only to compare: lower case, IPv6 without brackets and in its
/// short form.
pub fn normal_host(host: &str) -> String {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    match bare.parse::<Ipv6Addr>() {
        Ok(address) => address.to_string(),
        Err(_) => bare.to_lowercase(),
    }
}

/// The name as it is kept: control characters, such as the line break of a paste,
/// become spaces. None: nothing is left.
pub fn clean_name(text: &str) -> Option<String> {
    let text = text.replace(char::is_control, " ");
    let name = text.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// A text as one line: every run of control characters and line breaks becomes one space.
/// None are left at the ends.
pub fn clean_line(text: &str) -> String {
    let parts = text.split(is_control_or_break);
    let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    parts.join(" ").trim().to_owned()
}

/// The description as it is kept: one line. None: it is too long.
pub fn clean_description(text: &str) -> Option<String> {
    let line = clean_line(text);
    (line.len() <= MAX_TEXT_BYTES).then_some(line)
}

/// Unicode has two line breaks that are not control characters.
pub fn is_control_or_break(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}
