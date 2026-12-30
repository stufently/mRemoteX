//! The text of a file with settings, and where everything is in it.

use std::ops::Range;

use jsonc_parser::ast::{Object, ObjectProp, Value};
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, CommentCollectionStrategy, ParseOptions, parse_to_ast};
use mrx_core::Agent;
use serde::de::IgnoredAny;
use zeroize::Zeroizing;

use super::{MAX_FILE, Refused, Warning};

const BOM: &str = "\u{feff}";
/// Only comments: whether they are allowed is for `Json::read`.
const STRICT: ParseOptions = ParseOptions {
    allow_comments: true,
    allow_loose_object_property_names: false,
    allow_trailing_commas: false,
    allow_missing_commas: false,
    allow_single_quoted_strings: false,
    allow_hexadecimal_numbers: false,
    allow_unary_plus_numbers: false,
    allow_bare_decimal_point_numbers: false,
    allow_non_finite_numbers: false,
    allow_extended_string_escapes: false,
};

pub(super) struct Json<'a> {
    pub bom: &'a str,
    /// Without the BOM. All places are places in it.
    pub text: &'a str,
    /// None: nothing but white space.
    pub root: Option<Object<'a>>,
    comments: Vec<Range<usize>>,
}

impl<'a> Json<'a> {
    pub fn read(bytes: &'a [u8], agent: Agent) -> Result<Self, Refused> {
        if bytes.len() > MAX_FILE {
            return Err(Refused::TooLarge);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| Refused::NotJson)?;
        // Not even in a comment: no shell can keep it.
        if text.contains('\0') {
            return Err(Refused::NotJson);
        }
        let (bom, text) = match text.strip_prefix(BOM) {
            Some(rest) => (BOM, rest),
            None => ("", text),
        };
        let collect = CollectOptions {
            comments: CommentCollectionStrategy::Separate,
            tokens: false,
        };
        // The errors have pieces of the text.
        let parsed = parse_to_ast(text, &collect, &STRICT).map_err(|_| Refused::NotJson)?;
        let comments = parsed.comments.iter().flat_map(|map| map.all_comments());
        let comments: Vec<_> = comments.map(range).collect();
        let root = match parsed.value {
            // The library takes more for white space than JSON does.
            None if !comments.is_empty() => return Err(Refused::UnknownShape),
            None if !text.bytes().all(is_space) => return Err(Refused::NotJson),
            None => None,
            Some(value) => {
                check(text, &comments)?;
                match value {
                    Value::Object(root) => Some(root),
                    _ => return Err(Refused::UnknownShape),
                }
            }
        };
        // Of these agents only Qwen reads such a file.
        if !comments.is_empty() && agent != Agent::Qwen {
            return Err(Refused::Comments);
        }
        Ok(Self {
            bom,
            text,
            root,
            comments,
        })
    }

    pub fn has_comment(&self, place: &Range<usize>) -> bool {
        let mut comments = self.comments.iter();
        comments.any(|comment| comment.start < place.end && place.start < comment.end)
    }

    pub fn warnings(&self) -> Vec<Warning> {
        let is_on = |name| {
            let value = self.root.as_ref().and_then(|root| root.get_boolean(name));
            value.is_some_and(|value| value.value)
        };
        let known = [
            ("disableAllHooks", Warning::HooksOff),
            ("allowManagedHooksOnly", Warning::OnlyManagedHooks),
        ];
        let warnings = known.into_iter().filter(|(name, _)| is_on(name));
        warnings.map(|(_, warning)| warning).collect()
    }
}

/// A second opinion of a stricter reader: the agents have others than we do.
fn check(text: &str, comments: &[Range<usize>]) -> Result<(), Refused> {
    let mut plain = Zeroizing::new(text.as_bytes().to_vec());
    for comment in comments {
        plain[comment.clone()].fill(b' ');
    }
    let checked = serde_json::from_slice::<IgnoredAny>(&plain);
    checked.map(drop).map_err(|_| Refused::NotJson)
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

pub(super) fn range(node: &impl Ranged) -> Range<usize> {
    node.start()..node.end()
}

/// The property with this name. With two of them nobody knows which one the agent takes.
pub(super) fn only<'v, 'a>(
    object: &'v Object<'a>,
    name: &str,
) -> Result<Option<(usize, &'v ObjectProp<'a>)>, Refused> {
    let props = object.properties.iter().enumerate();
    let mut props = props.filter(|(_, prop)| prop.name.as_str() == name);
    let first = props.next();
    match props.next() {
        None => Ok(first),
        Some(_) => Err(Refused::UnknownShape),
    }
}
