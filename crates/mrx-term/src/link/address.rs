//! Which addresses may be opened. The system would also run a program or a file.

use url::Url;

/// In bytes, before and after the reading. Windows takes a little more.
const MAX_LEN: usize = 2048;

/// An address that a browser gets. There is no `Debug`: it can have a secret in it.
#[derive(Clone, PartialEq, Eq)]
pub struct WebAddress(Url);

impl WebAddress {
    /// Only `http` and `https` with a host, without a name or a password, and nothing that a
    /// person does not see or that could end the text elsewhere.
    pub fn parse(text: &str) -> Option<Self> {
        // The reading leaves some characters out, so they are looked for before it.
        if text.len() > MAX_LEN || text.chars().any(is_forbidden) {
            return None;
        }
        let (scheme, rest) = text.split_once("://")?;
        let is_web = ["http", "https"].map(|web| scheme.eq_ignore_ascii_case(web));
        // Without a host the reading would take the next part of the path for it.
        let host = rest.split(['/', '?', '#']).next()?;
        if !is_web.contains(&true) || host.is_empty() || host.contains('@') {
            return None;
        }
        let url = Url::parse(text).ok()?;
        (url.as_str().len() <= MAX_LEN).then_some(Self(url))
    }

    /// As it was read: in ASCII, and letters of other scripts in the host as `xn--`.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }
}

fn is_forbidden(c: char) -> bool {
    match c {
        // Browsers read it as a slash, others do not.
        '\\' | '<' | '>' => true,
        '"' | '\'' | '`' | '«' | '»' | '\u{2018}'..='\u{201f}' | '‹' | '›' => true,
        // Without a picture, or they turn the direction of the text.
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}' => true,
        '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => true,
        '\u{e0000}'..='\u{e007f}' => true,
        // In place of bytes that were no text.
        '\u{fffd}' => true,
        c => c.is_control() || c.is_whitespace(),
    }
}
