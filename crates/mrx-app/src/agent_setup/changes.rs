//! What the button would do, line by line: only our own text and safe paths.

use mrx_agent::hook::script;
use mrx_agent_setup::write::HookScript;
use mrx_agent_setup::{Goal, Row, State};

use super::shown::{Key, Shown, Work, is_new, key};
use crate::lines::{Line, item, title};
use crate::strings;
use crate::visible::visible_text;

pub fn changes(shown: &Shown, rows: &[Row], work: &Work) -> Vec<Line> {
    let mut lines = Vec::new();
    for row in rows.iter().filter(|row| row.has_step()) {
        let key = key(row);
        if work.chosen.contains(&key) {
            of_file(shown, row, &key, &mut lines);
        }
    }
    match work.hook {
        HookScript::Keep => {}
        HookScript::Write => {
            lines.push(title(strings::SCRIPT_PATH.to_owned()));
            lines.push(item(strings::SCRIPT_COMES.to_owned()));
            lines.extend(script::TEXT.lines().map(|line| item(visible_text(line))));
        }
        HookScript::Remove => {
            lines.push(title(strings::SCRIPT_PATH.to_owned()));
            lines.push(item(strings::SCRIPT_GOES.to_owned()));
        }
    }
    if shown.goal == Goal::Remove && !lines.is_empty() {
        lines.push(title(strings::COPIES_STAY.to_owned()));
    }
    lines
}

fn of_file(shown: &Shown, row: &Row, key: &Key, lines: &mut Vec<Line>) {
    let Some(file) = shown.file(key) else {
        return;
    };
    lines.push(title(visible_text(&row.path)));
    if file.real != file.path {
        lines.push(item(strings::behind_link(&visible_text(&file.real))));
    }
    let is_new = is_new(file);
    if !is_new {
        // The copy stands next to the real file.
        let name = file.real.rsplit('/').next().unwrap_or_default();
        lines.push(item(strings::copy_of_file(&visible_text(name))));
    }
    if let (Goal::SetUp, State::Known { added, .. }) = (shown.goal, &row.state) {
        let text = if is_new {
            strings::NEW_FILE
        } else {
            strings::NEW_LINES
        };
        lines.push(item(text.to_owned()));
        lines.extend(added.iter().map(|line| item(visible_text(line))));
    } else {
        lines.push(item(strings::LINES_GO.to_owned()));
    }
}
