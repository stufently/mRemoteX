//! The numbered lines of a dialog.

use super::Choice;

/// How a dialog writes them.
pub struct Look {
    /// Before the marker or the space in its place.
    pub inset: &'static str,
    /// Before the option that Enter would take.
    pub marker: char,
}

/// A line that begins an option.
struct Head<'a> {
    number: usize,
    is_marked: bool,
    label: &'a str,
}

/// An option and the lines under it.
pub struct Found<'a> {
    pub label: &'a str,
    /// Without the spaces before them.
    pub below: Vec<&'a str>,
}

impl Look {
    fn head<'a>(&self, line: &'a str) -> Option<Head<'a>> {
        let mut rest = line.strip_prefix(self.inset)?.chars();
        let is_marked = match rest.next()? {
            ' ' => false,
            sign if sign == self.marker => true,
            _ => return None,
        };
        let (number, label) = rest.as_str().strip_prefix(' ')?.split_once(". ")?;
        let is_number = number.len() == 1 && number.bytes().all(|byte| byte.is_ascii_digit());
        Some(Head {
            number: number.parse().ok().filter(|_| is_number)?,
            is_marked,
            label,
        })
    }

    /// `lines` end with the last option. Gives the line of the first one, too. None: a number is
    /// missing, not exactly one is marked, or there is something between them.
    pub fn read<'a>(&self, lines: &[&'a str]) -> Option<(usize, Vec<Found<'a>>)> {
        // The label begins behind the inset, the marker, the number and the spaces between.
        let deep = self.inset.len() + 5;
        let (mut found, mut below) = (Vec::new(), Vec::new());
        let (mut next, mut marked) = (None, 0);
        for (index, line) in lines.iter().enumerate().rev() {
            let Some(head) = self.head(line) else {
                let text = line.trim_start_matches(' ');
                if text.is_empty() || line.len() - text.len() < deep {
                    return None;
                }
                below.insert(0, text);
                continue;
            };
            if next.is_some_and(|next| next != head.number) {
                return None;
            }
            marked += usize::from(head.is_marked);
            let below = std::mem::take(&mut below);
            let label = head.label;
            found.insert(0, Found { label, below });
            match head.number {
                0 => return None,
                1 => return (marked == 1 && found.len() > 1).then_some((index, found)),
                number => next = Some(number - 1),
            }
        }
        None
    }
}

/// Of a permission: a long label goes on in the next line.
pub fn permissions(found: Vec<Found>) -> Vec<Choice> {
    let choices = found.into_iter().map(|option| {
        let mut label = option.label.to_owned();
        for part in option.below {
            label.push(' ');
            label.push_str(part);
        }
        Choice {
            label,
            note: String::new(),
            is_text: false,
        }
    });
    choices.collect()
}

/// Of a question: what is under a label describes it. The last one, `text`, is for an answer in the
/// own words of the person. Without it this is another dialog, such as one with several answers.
pub fn answers(found: Vec<Found>, text: &str) -> Option<Vec<Choice>> {
    let choices = found.into_iter().map(|option| Choice {
        label: option.label.to_owned(),
        note: option.below.join(" "),
        is_text: false,
    });
    let mut choices: Vec<_> = choices.collect();
    let last = choices.last_mut().filter(|last| last.label == text)?;
    last.is_text = true;
    // With boxes to tick it takes more than one key.
    let has_boxes = choices.iter().any(|choice| choice.label.starts_with('['));
    (!has_boxes).then_some(choices)
}
