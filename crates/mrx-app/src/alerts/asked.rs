//! What the dialog of an agent looks like in a notification.

use mrx_agent::dialog::{Dialog, Kind};

/// The question and what it is about, or the options to choose from.
pub fn text_of(dialog: &Dialog) -> String {
    let mut lines = vec![dialog.question.clone()];
    lines.extend(dialog.content.iter().cloned());
    if dialog.kind == Kind::Question {
        let options = (1..).zip(&dialog.options);
        let options = options.filter(|(_, option)| !option.is_text);
        let options = options.map(|(number, option)| match option.note.as_str() {
            "" => format!("{number}. {}", option.label),
            note => format!("{number}. {} – {note}", option.label),
        });
        lines.push(options.collect::<Vec<_>>().join("; "));
    }
    lines.retain(|line| !line.trim().is_empty());
    lines.join("\n")
}
