//! Puts entries of ours into the text and changes nothing else in it.

use std::ops::Range;

use jsonc_parser::ast::{ObjectProp, Value};
use mrx_agent::hook::events::HookEvent;
use zeroize::Zeroizing;

use super::cut::join;
use super::entries::{Entries, holder};
use super::json::{Json, range};
use super::ours::text;

/// Behind our entries in a file that had only white space. A new file ends with one line end, and this
/// is nothing that a person adds to it: an empty line would make an empty file of it in the end.
pub(super) const BLANK_END: &str = "\n \t\n";
const NEW_END: &str = "\n";
const UNIT: &str = "  ";

/// How the lines of the file look.
struct Look<'a> {
    text: &'a str,
    line_end: &'static str,
    unit: &'a str,
}

struct Piece {
    at: usize,
    text: String,
}

/// Puts in what is missing. The second part of the answer are our lines. `is_new`: there was no
/// file.
pub(super) fn insert(
    json: &Json,
    entries: &Entries,
    is_new: bool,
) -> (Zeroizing<Vec<u8>>, Vec<String>) {
    let look = Look::of(json);
    let mut pieces = Vec::new();
    let mut new_events: Vec<(&str, Vec<&HookEvent>)> = Vec::new();
    for event in &entries.missing {
        match new_events.iter_mut().find(|(name, _)| *name == event.name) {
            Some((_, events)) => events.push(event),
            None => new_events.push((event.name, vec![event])),
        }
    }
    // The lists that are there get our entries at their end.
    new_events.retain(|(name, events)| {
        let mut props = entries.events.iter();
        let list = props.find(|prop| prop.name.as_str() == *name);
        let Some(list) = list.and_then(|prop| prop.value.as_array()) else {
            return true;
        };
        let items = events.iter().map(|event| text(entries.agent, event));
        let last = list.elements.last().map(range);
        pieces.push(look.add(range(list).start, last, 3, items.collect()));
        false
    });
    let depth = if entries.holder.is_some() { 2 } else { 1 };
    let events = |indent: &str| -> Vec<String> {
        let list = |(name, events): &(&str, Vec<&HookEvent>)| {
            let items = events.iter().map(|event| text(entries.agent, event));
            let list = look.block('[', items.collect(), ']', indent);
            format!(r#""{name}": {list}"#)
        };
        new_events.iter().map(list).collect()
    };
    let ours = |indent: &str| {
        let inner = format!("{indent}{}", look.unit);
        let events = look.block('{', events(&inner), '}', indent);
        format!(r#""{}": {events}"#, holder(entries.agent))
    };
    match (&json.root, entries.holder) {
        (None, _) => {
            let end = if is_new { NEW_END } else { BLANK_END };
            let text = look.block('{', vec![ours(look.unit)], '}', "") + end;
            let at = json.text.len();
            pieces.push(Piece { at, text });
        }
        (Some(root), None) => {
            let last = root.properties.last().map(range);
            let indent = look.indent(last.as_ref(), depth);
            pieces.push(look.add(range(root).start, last, depth, vec![ours(&indent)]));
        }
        (Some(_), Some((_, holder))) if !new_events.is_empty() => {
            let last = last_event(holder);
            let indent = look.indent(last.as_ref(), depth);
            pieces.push(look.add(range(&holder.value).start, last, depth, events(&indent)));
        }
        (Some(_), Some(_)) => {}
    }
    put(json, pieces)
}

fn last_event(holder: &ObjectProp) -> Option<Range<usize>> {
    match &holder.value {
        Value::Object(events) => events.properties.last().map(range),
        _ => None,
    }
}

fn put(json: &Json, mut pieces: Vec<Piece>) -> (Zeroizing<Vec<u8>>, Vec<String>) {
    pieces.sort_by_key(|piece| piece.at);
    let mut parts = Vec::new();
    let mut added = Vec::new();
    let mut from = 0;
    for piece in &pieces {
        parts.extend([&json.text[from..piece.at], piece.text.as_str()]);
        from = piece.at;
        // The comma belongs to the line before.
        let lines = piece.text.trim_start_matches(',').lines();
        let lines = lines.filter(|line| !line.trim().is_empty());
        added.extend(lines.map(str::to_owned));
    }
    parts.push(&json.text[from..]);
    (join(json.bom, &parts), added)
}

impl<'a> Look<'a> {
    fn of(json: &Json<'a>) -> Self {
        let first_line = json.text.split_once('\n').map(|(line, _)| line);
        let line_end = match first_line {
            Some(line) if line.ends_with('\r') => "\r\n",
            _ => "\n",
        };
        let mut look = Self {
            text: json.text,
            line_end,
            unit: UNIT,
        };
        let first = json.root.as_ref().and_then(|root| root.properties.first());
        if let Some(indent) = first.and_then(|first| look.line_start(range(first).start)) {
            look.unit = if indent.is_empty() { UNIT } else { indent };
        }
        look
    }

    /// The white space before something that begins its line.
    fn line_start(&self, place: usize) -> Option<&'a str> {
        let (_, start) = self.text[..place].rsplit_once('\n')?;
        start
            .bytes()
            .all(|byte| matches!(byte, b' ' | b'\t'))
            .then_some(start)
    }

    /// Of a new item behind `last`.
    fn indent(&self, last: Option<&Range<usize>>, depth: usize) -> String {
        let same = last.and_then(|last| self.line_start(last.start));
        same.map_or_else(|| self.unit.repeat(depth), str::to_owned)
    }

    /// Items for a list or an object that is there and opens at `open`. Without a `last` one the
    /// first of ours touches the bracket, see `cut`.
    fn add(
        &self,
        open: usize,
        last: Option<Range<usize>>,
        depth: usize,
        items: Vec<String>,
    ) -> Piece {
        let between = format!(",{}{}", self.line_end, self.indent(last.as_ref(), depth));
        let text = items.join(&between);
        match last {
            Some(last) => Piece {
                at: last.end,
                text: between + &text,
            },
            None => Piece { at: open + 1, text },
        }
    }

    /// A list or an object of our own. `indent` is that of its line.
    fn block(&self, open: char, items: Vec<String>, close: char, indent: &str) -> String {
        let (end, unit) = (self.line_end, self.unit);
        let items = items.join(&format!(",{end}{indent}{unit}"));
        format!("{open}{end}{indent}{unit}{items}{end}{indent}{close}")
    }
}
