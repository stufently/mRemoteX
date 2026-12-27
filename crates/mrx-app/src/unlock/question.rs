//! What a person has to decide before the data can be opened.

use mrx_store::{Keep, OpenError, Problem};

use crate::saver::{Answer, AskedFile, FileInfo, Found};
use crate::strings;

pub struct Question {
    pub title: &'static str,
    pub text: String,
    /// Names of files, with their times.
    pub files: Vec<String>,
    /// What the choices do.
    pub advice: Vec<String>,
    pub choices: Vec<Choice>,
    /// The button that changes nothing. None: it closes the program.
    pub back: Option<Answer>,
}

pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
    pub answer: Answer,
}

const COPY: Choice = Choice {
    id: "use-copy",
    label: strings::USE_PREVIOUS_COPY,
    answer: Answer::UsePreviousCopy,
};

/// None: there is nothing to ask. `can_try`: somebody could open the folder again.
pub fn of(found: Found, can_try: bool) -> Option<Question> {
    Some(match found {
        Found::Open(_) | Found::Locked { .. } => return None,
        Found::Problem(problem, copy) => about(problem, &copy),
        Found::DamagedVault { copy } => Question {
            title: strings::FILE_DAMAGED,
            text: strings::vault_damaged(copy.is_some()),
            files: copy.iter().map(strings::file_line).collect(),
            advice: vec![strings::START_OVER_IS_POSSIBLE.into()],
            choices: copy
                .map(|_| COPY)
                .into_iter()
                .chain([forgotten()])
                .collect(),
            back: None,
        },
        Found::Conflict(files) => Question {
            title: strings::CONFLICT,
            text: strings::CONFLICT_TEXT.into(),
            files: files.iter().map(strings::file_line).collect(),
            advice: vec![
                strings::USE_OPEN_FILES_ADVICE.into(),
                strings::USE_VAULT_ADVICE.into(),
            ],
            choices: vec![
                Choice {
                    id: "use-open-files",
                    label: strings::USE_OPEN_FILES,
                    answer: Answer::Keep(Keep::OpenFiles),
                },
                Choice {
                    id: "use-vault",
                    label: strings::USE_VAULT,
                    answer: Answer::Keep(Keep::Vault),
                },
            ],
            back: None,
        },
        Found::StartOver(files) => start_over(files),
        Found::Stopped(error) => stopped(&error, can_try),
    })
}

fn forgotten() -> Choice {
    Choice {
        id: "start-over",
        label: strings::START_OVER,
        answer: Answer::AskToStartOver,
    }
}

fn about(problem: Problem, copy: &FileInfo) -> Question {
    let (file, title, has_copy) = match problem {
        Problem::Damaged {
            file,
            previous_copy,
        } => (file, strings::FILE_DAMAGED, previous_copy),
        Problem::Missing { file } => (file, strings::FILE_MISSING, true),
    };
    let without = Choice {
        id: "start-without",
        label: strings::START_WITHOUT,
        answer: Answer::StartWithout,
    };
    Question {
        title,
        text: strings::problem(problem),
        files: has_copy
            .then(|| strings::file_line(copy))
            .into_iter()
            .collect(),
        advice: vec![strings::without(file).into()],
        choices: has_copy
            .then_some(COPY)
            .into_iter()
            .chain([without])
            .collect(),
        back: None,
    }
}

fn start_over(files: Vec<AskedFile>) -> Question {
    let nothing_open = files.is_empty();
    let can_agree = files.iter().all(|file| file.shown.is_readable());
    let mut advice = vec![strings::START_OVER_ADVICE.to_owned()];
    if !nothing_open {
        advice.insert(0, strings::OPEN_FILES_CAN_BE_NEWER.into());
    }
    Question {
        title: strings::START_OVER_TITLE,
        text: strings::start_over(nothing_open).into(),
        files: files.iter().map(strings::asked_line).collect(),
        advice,
        // Nobody can agree to delete a file that cannot be read.
        choices: can_agree
            .then(|| Choice {
                id: "delete-and-start-over",
                label: match nothing_open {
                    true => strings::START_OVER,
                    false => strings::DELETE_THEM,
                },
                // Exactly the files on the screen.
                answer: Answer::StartOver(files.into_iter().map(|file| file.shown).collect()),
            })
            .into_iter()
            .collect(),
        back: Some(Answer::Cancel),
    }
}

fn stopped(error: &OpenError, can_try: bool) -> Question {
    // Nothing helps against a newer file but the newer program.
    let can_try = can_try && !matches!(error, OpenError::Newer { .. });
    Question {
        title: strings::CANNOT_OPEN,
        text: strings::stopped(error),
        files: Vec::new(),
        advice: Vec::new(),
        choices: can_try
            .then_some(Choice {
                id: "open-again",
                label: strings::TRY_AGAIN,
                answer: Answer::OpenAgain,
            })
            .into_iter()
            .collect(),
        back: None,
    }
}
