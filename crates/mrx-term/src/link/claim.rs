//! Whether the text of a link says that it goes somewhere else.

use super::address::WebAddress;

/// Names of files such as `main.rs` look like hosts too. A question too many does no harm.
pub(super) fn names_other_host(text: &str, address: &WebAddress) -> bool {
    let ends = |c: char| c.is_whitespace() || "\"'`<>()[]{}|,;".contains(c);
    text.split(ends).any(|word| is_other(word, address))
}

fn is_other(word: &str, address: &WebAddress) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let rest = match word.split_once("://") {
        Some((_, rest)) => rest,
        None if begins_with_host(word) => word,
        None => return false,
    };
    // What cannot be read is no address of this host.
    WebAddress::parse(&format!("https://{rest}"))
        .is_none_or(|named| without_www(named.host()) != without_www(address.host()))
}

/// A name with a dot, or four numbers.
fn begins_with_host(word: &str) -> bool {
    let host = word.split(['/', '?', '#', ':']).next().unwrap_or_default();
    let labels: Vec<_> = host.split('.').collect();
    let is_label = |label: &&str| {
        !label.is_empty()
            && label
                .chars()
                .all(|c| c.is_alphanumeric() || "-_".contains(c))
    };
    let is_number = |label: &&str| label.chars().all(|c| c.is_ascii_digit());
    let is_name = |last: &str| last.chars().count() > 1 && last.chars().all(char::is_alphabetic);
    labels.iter().all(is_label)
        && match labels[..] {
            [] | [_] => false,
            [_, _, _, _] if labels.iter().all(is_number) => true,
            [.., last] => is_name(last) || last.starts_with("xn--"),
        }
}

fn without_www(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}
