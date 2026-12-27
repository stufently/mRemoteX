//! One line: a keyword and its arguments, split as `ssh` does it.

/// What `ssh` takes for blank around a line and after the keyword.
const BLANK: [char; 4] = [' ', '\t', '\r', '\n'];

pub(super) struct Line {
    /// In lower case.
    pub(super) keyword: String,
    /// As it stands in the file.
    pub(super) spelling: String,
    /// Without quotes, escapes and the comment.
    pub(super) args: Vec<String>,
    /// All after the keyword, as it stands in the file.
    pub(super) rest: String,
}

pub(super) struct BadLine;

/// None: nothing but a comment, or empty.
pub(super) fn line(text: &str) -> Result<Option<Line>, BadLine> {
    // For `ssh` a text ends there. Such a file is most likely UTF-16.
    let text = text.split('\0').next().unwrap_or_default();
    let text = text.trim_end_matches(|c| BLANK.contains(&c) || c == '\u{c}');
    let mut parts = keyword(text);
    // Blanks before the keyword look like an empty one.
    if let Some((word, rest)) = &parts
        && word.is_empty()
    {
        parts = keyword(rest);
    }
    let Some((spelling, rest)) = parts else {
        return Ok(None);
    };
    if spelling.is_empty() || spelling.starts_with('#') {
        return Ok(None);
    }
    let rest = rest.trim_start_matches(BLANK);
    if rest.is_empty() {
        return Err(BadLine);
    }
    Ok(Some(Line {
        keyword: spelling.to_ascii_lowercase(),
        spelling,
        args: arguments(rest).ok_or(BadLine)?,
        rest: rest.to_owned(),
    }))
}

/// The first word and what comes after it and one `=`. None: its quote never ends, and
/// `ssh` passes over such a line.
fn keyword(text: &str) -> Option<(String, &str)> {
    let is_end = |c: char| BLANK.contains(&c) || c == '"' || c == '=';
    let Some(end) = text.find(is_end) else {
        return Some((text.to_owned(), ""));
    };
    // Every end is one byte.
    let (word, after) = (&text[..end], &text[end + 1..]);
    if text[end..].starts_with('"') {
        let (quoted, after) = after.split_once('"')?;
        return Some((format!("{word}{quoted}"), after.trim_start_matches(BLANK)));
    }
    let after = after.trim_start_matches(BLANK);
    let second = if text[end..].starts_with('=') {
        None
    } else {
        after.strip_prefix('=')
    };
    let after = second.map_or(after, |after| after.trim_start_matches(BLANK));
    Some((word.to_owned(), after))
}

/// None: a quote never ends.
fn arguments(text: &str) -> Option<Vec<String>> {
    let is_gap = |c: char| c == ' ' || c == '\t';
    let mut args = Vec::new();
    let mut rest = text.trim_start_matches(is_gap);
    while !rest.is_empty() && !rest.starts_with('#') {
        let mut arg = String::new();
        let mut quote = None;
        let mut signs = rest.char_indices().peekable();
        let mut end = rest.len();
        while let Some((place, sign)) = signs.next() {
            match (sign, quote) {
                // Any other backslash is a sign like the rest, as in the paths of Windows.
                ('\\', _) => {
                    let is_escape = |&(_, next): &(usize, char)| {
                        matches!(next, '\'' | '"' | '\\') || (next == ' ' && quote.is_none())
                    };
                    arg.push(signs.next_if(is_escape).map_or(sign, |(_, next)| next));
                }
                (_, None) if is_gap(sign) => {
                    end = place;
                    break;
                }
                ('"' | '\'', None) => quote = Some(sign),
                (_, Some(open)) if sign == open => quote = None,
                _ => arg.push(sign),
            }
        }
        if quote.is_some() {
            return None;
        }
        args.push(arg);
        rest = rest[end..].trim_start_matches(is_gap);
    }
    Some(args)
}
