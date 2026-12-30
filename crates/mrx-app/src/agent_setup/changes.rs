//! What the button would do, line by line: only our own text and safe paths.

use mrx_agent::hook::script;
use mrx_agent_setup::write::{HookScript, Step};
use mrx_agent_setup::{Goal, Row, State};

use super::shown::{Key, Shown, Work, is_new, key};
use crate::lines::{Line, item, spoken_item, title};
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
            // Before the script, which is long.
            own_files(shown.goal, &work.steps, &mut lines);
            lines.push(title(strings::SCRIPT_PATH.to_owned()));
            lines.push(item(strings::SCRIPT_BECOMES_COPY.to_owned()));
            lines.push(item(strings::SCRIPT_COMES.to_owned()));
            lines.extend(numbered(script::TEXT.lines(), strings::script_line));
        }
        HookScript::Remove => {
            lines.push(title(strings::SCRIPT_PATH.to_owned()));
            lines.push(item(strings::SCRIPT_GOES.to_owned()));
            lines.push(item(strings::SCRIPT_BECOMES_COPY.to_owned()));
        }
    }
    if work.hook != HookScript::Write && !lines.is_empty() {
        own_files(shown.goal, &work.steps, &mut lines);
    }
    if shown.goal == Goal::Remove && !lines.is_empty() {
        lines.push(title(strings::COPIES_STAY.to_owned()));
    }
    lines
}

/// What the script needs for itself. The button does not count these files: they are not there
/// afterwards, but for the list of the folders.
fn own_files(goal: Goal, steps: &[Step], lines: &mut Vec<Line>) {
    lines.push(title(strings::OWN_FILES.to_owned()));
    let mut add = |text: &str| lines.push(item(text.to_owned()));
    if goal == Goal::SetUp && steps.iter().any(Step::is_creation) {
        add(strings::FOLDERS_COME);
    }
    if steps.iter().any(Step::is_deletion) {
        add(strings::FOLDERS_GO);
    }
    add(strings::LOCK);
    add(strings::NEW_NAME);
    if steps
        .iter()
        .any(|step| step.is_deletion() && !step.keeps_copy())
    {
        add(strings::NAME_FOR_A_MOMENT);
    }
}

/// With words for a screen reader, which does not see under which title they stand.
fn numbered<'a>(
    lines: impl Iterator<Item = &'a str>,
    say: fn(usize, &str) -> String,
) -> impl Iterator<Item = Line> {
    (1..).zip(lines).map(move |(number, line)| {
        let text = visible_text(line);
        let spoken = say(number, text.trim_start());
        spoken_item(text, spoken)
    })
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
    // The copy stands next to the real file.
    let name = file.real.rsplit('/').next().unwrap_or_default();
    let name = visible_text(name);
    if let Some(step) = row.step().filter(|step| step.is_deletion()) {
        lines.push(item(match step.keeps_copy() {
            true => strings::file_becomes_copy(&name),
            false => strings::FILE_GOES.to_owned(),
        }));
        return;
    }
    if !is_new {
        lines.push(item(strings::copy_of_file(&name)));
    }
    if let (Goal::SetUp, State::Known { added, .. }) = (shown.goal, &row.state) {
        let text = if is_new {
            strings::NEW_FILE
        } else {
            strings::NEW_LINES
        };
        lines.push(item(text.to_owned()));
        lines.extend(numbered(
            added.iter().map(String::as_str),
            strings::added_line,
        ));
    } else {
        lines.push(item(strings::LINES_GO.to_owned()));
    }
}
