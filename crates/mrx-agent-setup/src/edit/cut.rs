//! Takes entries of ours out of the text, and what was around them only because of them.
//!
//! `insert` leaves a sign for this: right behind the bracket of a list or an object that was there
//! before, our first entry begins without a space. In what we have made ourselves there is one.

use std::ops::Range;

use jsonc_parser::ast::Value;
use zeroize::Zeroizing;

use super::Refused;
use super::entries::{Entries, Entry};
use super::insert::BLANK_END;
use super::json::{Json, range};

type Places = Vec<Range<usize>>;

pub(super) struct Rest {
    /// None: the file was not there before our entries.
    pub text: Option<Zeroizing<Vec<u8>>>,
    /// An entry of somebody else stood behind one of ours in a list.
    pub others_move: bool,
}

/// What is left in a list or an object without some of its items.
enum Left {
    Without(Places),
    /// All of it was ours.
    Nothing,
}

pub(super) fn cut(
    json: &Json,
    entries: &Entries,
    is_cut: impl Fn(&Entry) -> bool,
) -> Result<Rest, Refused> {
    let cuts: Vec<_> = entries.found.iter().filter(|entry| is_cut(entry)).collect();
    let mut rest = Rest {
        text: None,
        others_move: false,
    };
    let mut places = Places::new();
    let mut events = Vec::new();
    for (index, event) in entries.events.iter().enumerate() {
        let here: Vec<_> = cuts.iter().filter(|entry| entry.event == index).collect();
        let is_gone = match &event.value {
            Value::Array(list) if !here.is_empty() => {
                let mut items = Vec::new();
                for (element, value) in list.elements.iter().enumerate() {
                    let hooks = here.iter().filter(|entry| entry.element == element);
                    let hooks: Vec<_> = hooks.map(|entry| entry.hook).collect();
                    let is_gone = is_gone(json, value, &hooks, &mut places, &mut rest)?;
                    items.push((range(value), is_gone));
                }
                rest.others_move |= do_others_move(&items);
                take(left(json, range(list).start, &items)?, &mut places)
            }
            _ => false,
        };
        events.push((range(event), is_gone));
    }
    let mut is_all = false;
    if let (Some((holder, prop)), Some(root)) = (entries.holder, &json.root) {
        let is_gone = take(left(json, range(&prop.value).start, &events)?, &mut places);
        let props = root.properties.iter().enumerate();
        let props: Vec<_> = props
            .map(|(index, prop)| (range(prop), is_gone && index == holder))
            .collect();
        is_all = take(left(json, range(root).start, &props)?, &mut places);
    }
    rest.text = match &json.root {
        Some(_) if is_all && json.has_comment(&(0..json.text.len())) => {
            return Err(Refused::Comments);
        }
        Some(root) if is_all => {
            let root = range(root);
            let (before, after) = (&json.text[..root.start], &json.text[root.end..]);
            // It had nothing but white space.
            (after == BLANK_END).then(|| join(json.bom, &[before]))
        }
        _ => Some(without(json, places)?),
    };
    Ok(rest)
}

/// Whether the element goes away with all that is in it. Of a group with hooks of others only ours
/// go, into `places`.
fn is_gone(
    json: &Json,
    element: &Value,
    cuts: &[Option<usize>],
    places: &mut Places,
    rest: &mut Rest,
) -> Result<bool, Refused> {
    let group = element
        .as_object()
        .and_then(|group| group.get_array("hooks"));
    let (Some(hooks), Some(Some(_))) = (group, cuts.first()) else {
        return Ok(!cuts.is_empty());
    };
    let items = hooks.elements.iter().enumerate();
    let items: Vec<_> = items
        .map(|(index, hook)| (range(hook), cuts.contains(&Some(index))))
        .collect();
    if items.iter().all(|(_, is_cut)| *is_cut) {
        return Ok(true);
    }
    rest.others_move |= do_others_move(&items);
    Ok(take(left(json, range(hooks).start, &items)?, places))
}

/// Whether something stays behind an item that goes, and so gets another number.
fn do_others_move(items: &[(Range<usize>, bool)]) -> bool {
    let mut items = items.iter().skip_while(|(_, is_cut)| !is_cut);
    items.any(|(_, is_cut)| !is_cut)
}

/// `open` is the place of the bracket, `items` are all that is behind it and whether they go.
fn left(json: &Json, open: usize, items: &[(Range<usize>, bool)]) -> Result<Left, Refused> {
    let mut places = Places::new();
    let mut index = 0;
    while index < items.len() {
        if !items[index].1 {
            index += 1;
            continue;
        }
        let first = index;
        while items.get(index).is_some_and(|(_, is_cut)| *is_cut) {
            index += 1;
        }
        let (start, end) = (items[first].0.start, items[index - 1].0.end);
        places.push(match (first.checked_sub(1), items.get(index)) {
            // With the comma before it, or with the one behind it.
            (Some(before), _) => items[before].0.end..end,
            (None, Some((behind, _))) => start..behind.start,
            (None, None) if start == open + 1 => start..end,
            (None, None) => return Ok(Left::Nothing),
        });
    }
    if places.iter().any(|place| json.has_comment(place)) {
        return Err(Refused::Comments);
    }
    Ok(Left::Without(places))
}

fn take(left: Left, places: &mut Places) -> bool {
    match left {
        Left::Nothing => true,
        Left::Without(more) => {
            places.extend(more);
            false
        }
    }
}

fn without(json: &Json, mut places: Places) -> Result<Zeroizing<Vec<u8>>, Refused> {
    // They never overlap: a place inside of something that goes away is not in the list.
    places.sort_by_key(|place| place.start);
    let mut parts = Vec::new();
    let mut from = 0;
    for place in places {
        parts.push(
            json.text
                .get(from..place.start)
                .ok_or(Refused::UnknownShape)?,
        );
        from = place.end;
    }
    parts.push(&json.text[from..]);
    Ok(join(json.bom, &parts))
}

/// In one piece from the start: a text that grows leaves copies in the memory.
pub(super) fn join(bom: &str, parts: &[&str]) -> Zeroizing<Vec<u8>> {
    let length = bom.len() + parts.iter().map(|part| part.len()).sum::<usize>();
    let mut text = Zeroizing::new(Vec::with_capacity(length));
    text.extend_from_slice(bom.as_bytes());
    for part in parts {
        text.extend_from_slice(part.as_bytes());
    }
    text
}
