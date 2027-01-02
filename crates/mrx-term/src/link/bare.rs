//! Addresses without `https://`, as people and agents write them: `github.com/owner/repo`.

/// Ends of names that are not also ends of files, such as `.rs`, `.py`, `.sh` or `.zip`.
const KNOWN: [&str; 44] = [
    "ai", "app", "au", "biz", "br", "by", "ca", "ch", "cloud", "cn", "co", "com", "cz", "de",
    "dev", "edu", "es", "eu", "fi", "fr", "gov", "info", "io", "it", "jp", "kz", "me", "net", "nl",
    "no", "online", "org", "page", "ru", "se", "site", "su", "tech", "tv", "ua", "uk", "us",
    "xn--p1ai", "xyz",
];

/// Where such an address begins: `www.` and a name, or a name with a known end and a path. A name
/// in a path, such as `/etc/nginx/example.com/a`, or after an `@` is none.
pub(super) fn start(text: &[char]) -> Option<usize> {
    let opens = |c: char| "([{',;".contains(c);
    (0..text.len()).find(|&at| (at == 0 || opens(text[at - 1])) && is_address(&text[at..]))
}

fn is_address(text: &[char]) -> bool {
    let in_name = |c: &char| c.is_ascii_alphanumeric() || *c == '-' || *c == '.';
    let end = text.iter().position(|c| !in_name(c)).unwrap_or(text.len());
    let name: String = text[..end].iter().map(char::to_ascii_lowercase).collect();
    let mut rest = text[end..].iter().copied().peekable();
    if rest.next_if_eq(&':').is_some() {
        while rest.next_if(char::is_ascii_digit).is_some() {}
    }
    let has_path = rest.next() == Some('/') && rest.next().is_some_and(char::is_alphanumeric);
    // The full stop of a sentence can come after it.
    let labels: Vec<_> = name.trim_end_matches('.').split('.').collect();
    let (Some(last), false) = (labels.last(), labels.iter().any(|label| label.is_empty())) else {
        return false;
    };
    let is_word = last.len() > 1 && last.chars().all(|c| c.is_ascii_alphabetic());
    match labels[..] {
        ["www", _, _, ..] => is_word,
        [_, _, ..] => has_path && KNOWN.contains(last),
        _ => false,
    }
}
