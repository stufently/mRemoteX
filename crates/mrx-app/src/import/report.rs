//! What was found in a file and what of it is new, line by line. A name out of the file is safe to
//! show here.

use std::collections::BTreeMap;

use gpui_kit::SharedString;
use mrx_core::{ImportPlan, Origin};
use mrx_import::{Contents, Note, NoteKind};

use crate::strings;
use crate::visible::{short_text, visible_text};

#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub text: SharedString,
    /// Belongs to the line above it.
    pub is_item: bool,
}

fn title(text: String) -> Line {
    Line {
        text: text.into(),
        is_item: false,
    }
}

fn item(text: String) -> Line {
    Line {
        text: text.into(),
        is_item: true,
    }
}

/// `is_done`: after the import.
pub fn report(contents: &Contents, plan: &ImportPlan, is_done: bool) -> Vec<Line> {
    let mut lines = vec![title(strings::import_added(
        is_done,
        plan.folders,
        plan.servers,
    ))];
    if !plan.foreign.is_empty() {
        let mut protocols = BTreeMap::new();
        for (protocol, number) in &plan.foreign {
            *protocols.entry(short_text(protocol)).or_default() += number;
        }
        lines.push(title(strings::import_foreign(&protocols)));
    }
    if plan.passwords > 0 {
        lines.push(title(strings::import_passwords(plan.passwords)));
    }
    if plan.known > 0 {
        lines.push(title(strings::import_known(plan.known, plan.filled)));
    }
    let names = Names::of(contents, plan);
    skipped(contents, plan, &names, &mut lines);
    if !plan.foreign_password.is_empty() {
        let text = strings::other_folder_password(plan.foreign_password.len());
        lines.push(title(text));
        let origins = plan.foreign_password.iter();
        lines.extend(origins.map(|origin| item(names.get(origin))));
    }
    if !plan.no_user.is_empty() {
        lines.push(title(strings::import_no_user(plan.no_user.len())));
        let origins = plan.no_user.iter();
        lines.extend(origins.map(|origin| item(names.get(origin))));
    }
    for note in &contents.notes {
        if why_skipped(note).is_none() {
            lines.push(title(strings::import_note(note)));
            let names = note.names.iter();
            lines.extend(names.map(|name| item(visible_text(name))));
        }
    }
    lines
}

fn why_skipped(note: &Note) -> Option<&'static str> {
    match note.kind {
        NoteKind::NoAddress => Some(strings::NO_ADDRESS),
        NoteKind::BadAddress => Some(strings::BAD_ADDRESS),
        NoteKind::BadProtocol => Some(strings::BAD_PROTOCOL),
        _ => None,
    }
}

fn skipped(contents: &Contents, plan: &ImportPlan, names: &Names, lines: &mut Vec<Line>) {
    let row = |name: String, why| item(strings::import_row(&name, why));
    let notes = contents.notes.iter();
    let of_notes = notes.filter_map(|note| Some((note, why_skipped(note)?)));
    let of_notes = of_notes.flat_map(|(note, why)| {
        let names = note.names.iter();
        names.map(move |name| row(visible_text(name), why))
    });
    let too_deep = plan.too_deep.iter();
    let too_deep = too_deep.map(|origin| row(names.get(origin), strings::TOO_DEEP));
    let rows: Vec<_> = of_notes.chain(too_deep).collect();
    if !rows.is_empty() {
        lines.push(title(strings::import_skipped(rows.len())));
        lines.extend(rows);
    }
}

/// Every command out of the file, and whose it is. Nothing of it is cut.
pub fn commands(contents: &Contents) -> Vec<Line> {
    let nodes = contents.import.nodes.iter();
    let commands = nodes.filter_map(|node| {
        let command = node.own.login_command.as_ref()?;
        (!command.is_empty()).then(|| (visible_text(&node.name), visible_text(command)))
    });
    commands
        .map(|(name, command)| title(strings::import_row(&name, &command)))
        .collect()
}

/// The list has nothing for the tree, and that is because the tree has it all.
pub fn is_all_known(plan: &ImportPlan) -> bool {
    !plan.changes_anything() && plan.known > 0 && plan.too_deep.is_empty()
}

/// Of the nodes that the plan names by their origin.
struct Names<'a>(BTreeMap<&'a Origin, &'a str>);

impl<'a> Names<'a> {
    fn of(contents: &'a Contents, plan: &ImportPlan) -> Self {
        let named = [&plan.too_deep, &plan.foreign_password, &plan.no_user];
        if named.iter().all(|origins| origins.is_empty()) {
            return Self(BTreeMap::new());
        }
        let nodes = contents.import.nodes.iter();
        Self(nodes.map(|node| (&node.origin, &*node.name)).collect())
    }

    fn get(&self, origin: &Origin) -> String {
        visible_text(self.0.get(origin).copied().unwrap_or_default())
    }
}
