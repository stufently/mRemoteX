//! One report: pairs of a key and a value with `:` between them, in any order.

use std::str;

use base64::Engine as _;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

use super::MAX_SEQUENCE;
use crate::{Reason, Status};

/// Of a sequence that ends with one byte.
const MAX_REPORT: usize = MAX_SEQUENCE - b"\x1b]7501;\x07".len();
const MAX_KEY: usize = 16;
const MAX_APP: usize = 32;
const MAX_ID: usize = 128;
const MAX_LEVELS: usize = 8;
const MAX_LEVEL: usize = 32;
/// In base64, and decoded.
const MAX_MESSAGE: (usize, usize) = (2732, 2048);
const MAX_TITLE: (usize, usize) = (256, 192);

/// The programs write the base64 with and without the `=` at its end.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// What a program says about itself or about a part of its work.
pub struct Report {
    /// The path of a part, such as `startup/trust`. None: the program itself.
    pub id: Option<String>,
    /// None: this record goes, together with those under it.
    pub status: Option<Status>,
    /// The name of the program.
    pub app: Option<String>,
    pub message: Option<String>,
}

/// The last value of each key.
#[derive(Default)]
struct Values<'a> {
    state: &'a [u8],
    kind: &'a [u8],
    app: &'a [u8],
    message: &'a [u8],
    title: &'a [u8],
    id: Option<&'a [u8]>,
}

/// None: it does not count at all. A pair that is broken or unknown is only left out, but a value
/// above its limit, a broken text and a wrong path spoil the whole report.
pub fn parse(report: &[u8]) -> Option<Report> {
    if report.len() > MAX_REPORT {
        return None;
    }
    let mut values = Values::default();
    for pair in report.split(|byte| *byte == b':') {
        values.take(pair)?;
    }
    let status = match values.state {
        b"clear" => None,
        b"idle" => Some(Status::Idle),
        b"working" => Some(Status::Working),
        b"done" => Some(Status::Done),
        b"error" => Some(Status::Error),
        b"blocked" => Some(Status::NeedsInput(reason(values.kind))),
        _ => return None,
    };
    // Nobody shows the title, but it must be as good as the message.
    text(values.title, MAX_TITLE.1)?;
    Some(Report {
        id: match values.id {
            Some(id) => Some(path(id)?),
            None => None,
        },
        status,
        app: name(values.app),
        message: Some(text(values.message, MAX_MESSAGE.1)?).filter(|text| !text.is_empty()),
    })
}

impl<'a> Values<'a> {
    /// None: the report does not count.
    fn take(&mut self, pair: &'a [u8]) -> Option<()> {
        let (key, value) = match pair.iter().position(|byte| *byte == b'=') {
            Some(at) => (trim(&pair[..at]), Some(trim(&pair[at + 1..]))),
            None => (trim(pair), None),
        };
        let value = value.filter(|value| value.iter().all(|byte| is_of_value(*byte)));
        if key == b"id" {
            // Without its path it would be a report about the program itself.
            self.id = Some(value.unwrap_or_default());
            return (self.id?.len() <= MAX_ID).then_some(());
        }
        let Some(value) = value.filter(|_| key.iter().all(u8::is_ascii_lowercase)) else {
            return Some(());
        };
        let (place, limit) = match key {
            b"state" => (&mut self.state, MAX_REPORT),
            b"kind" => (&mut self.kind, MAX_REPORT),
            b"app" => (&mut self.app, MAX_APP),
            b"msg" => (&mut self.message, MAX_MESSAGE.0),
            b"title" => (&mut self.title, MAX_TITLE.0),
            _ => return (key.len() <= MAX_KEY).then_some(()),
        };
        *place = value;
        (value.len() <= limit).then_some(())
    }
}

fn trim(mut text: &[u8]) -> &[u8] {
    while let [b' ', rest @ ..] | [rest @ .., b' '] = text {
        text = rest;
    }
    text
}

fn is_of_value(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_.,+/=-".contains(&byte)
}

fn is_of_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte)
}

fn reason(kind: &[u8]) -> Option<Reason> {
    match kind {
        b"permission" => Some(Reason::Permission),
        b"question" => Some(Reason::Question),
        b"auth" => Some(Reason::Auth),
        _ => None,
    }
}

/// A name with other letters is no name.
fn name(app: &[u8]) -> Option<String> {
    let good = !app.is_empty() && app.iter().all(|byte| is_of_name(*byte));
    str::from_utf8(app).ok().filter(|_| good).map(str::to_owned)
}

fn path(id: &[u8]) -> Option<String> {
    let levels = || id.split(|byte| *byte == b'/');
    let is_level = |level: &[u8]| {
        (1..=MAX_LEVEL).contains(&level.len()) && level.iter().all(|byte| is_of_name(*byte))
    };
    let good = levels().count() <= MAX_LEVELS && levels().all(is_level);
    str::from_utf8(id).ok().filter(|_| good).map(str::to_owned)
}

/// None: it is broken, too long, or has a control character.
fn text(base64: &[u8], limit: usize) -> Option<String> {
    let mut text = String::from_utf8(BASE64.decode(base64).ok()?).ok()?;
    if text.len() > limit || text.contains(char::is_control) {
        return None;
    }
    // It can stay for days, and the decoder takes more room than it needs.
    text.shrink_to_fit();
    Some(text)
}
