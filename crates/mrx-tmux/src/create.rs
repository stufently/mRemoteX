//! Creates a session.

use std::fmt;

use crate::mark::{line, number};
use crate::poll::key;
use crate::quote::{argument, no_format, sh};
use crate::{Mark, Script, SessionKey};

const MAX_NAME: usize = 100;
/// Of an explanation of tmux.
const MAX_REASON: usize = 300;
/// Without `--no-daemon` all windows of Codex share a process, whose hooks do not know their panes.
/// Only a newer Codex has it, and only the shell of the session knows which one it finds, so that
/// shell asks. `sh` makes it one line for every shell, and `exec` runs Codex once, however it ends.
const CODEX: &str = "sh -c 'codex --no-daemon -V >/dev/null 2>&1 </dev/null \
                     && exec codex --no-daemon; exec codex'";

#[derive(Clone, PartialEq, Eq)]
pub struct NewSession {
    pub name: String,
    /// Empty: the home folder. "~/" is the home folder, too, and so is the start of a path
    /// without a slash in front.
    pub folder: String,
    /// Is typed into the shell of the session, without control characters. Empty: nothing. Only
    /// "codex" becomes a line that also works without its background process.
    pub command: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BadName {
    Empty,
    /// More than 100 characters.
    TooLong,
    /// Some version of tmux refuses this character or writes another one.
    Character(char),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Created {
    pub key: SessionKey,
    /// The session is there, but a setting was not made or the command was not typed.
    pub incomplete: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub enum CreateProblem {
    /// Found before anything runs.
    BadName(BadName),
    NameTaken,
    /// Also for a folder with a NUL, which cannot be. That is found before anything runs.
    NoFolder,
    NoTmux,
    /// The server of tmux ended while it was asked, so the session is not there. The next
    /// call starts a new server.
    TmuxEnded,
    /// Nothing was created. The words of the server, not cleaned for the screen: they can
    /// repeat the name.
    Refused(String),
    /// The answer ends too early or says too little: the session may be there.
    Unknown,
}

/// Without the names.
impl fmt::Debug for NewSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NewSession")
    }
}

impl fmt::Debug for CreateProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadName(_) => "BadName",
            Self::NameTaken => "NameTaken",
            Self::NoFolder => "NoFolder",
            Self::NoTmux => "NoTmux",
            Self::TmuxEnded => "TmuxEnded",
            Self::Refused(_) => "Refused",
            Self::Unknown => "Unknown",
        })
    }
}

/// Whether every supported tmux keeps the name as it is.
pub fn check_name(name: &str) -> Result<(), BadName> {
    if name.is_empty() {
        return Err(BadName::Empty);
    }
    if name.chars().count() > MAX_NAME {
        return Err(BadName::TooLong);
    }
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        // tmux 3.3 and 3.4 write a backslash before what looks like a variable, and at
        // the end.
        let variable = |next: &char| next.is_ascii_alphabetic() || matches!(next, '_' | '{');
        if c.is_control()
            || matches!(c, '.' | ':' | '\\')
            || c == '$' && chars.peek().is_none_or(variable)
        {
            return Err(BadName::Character(c));
        }
    }
    Ok(())
}

/// All in one call of tmux: with `destroy-unattached` for every session a new one without a
/// client would end at once. Nothing there has a `-t`: a name like "$0" would mean another
/// session. The folder is not given to tmux, which would take the home folder in silence if
/// it is missing.
pub fn script(new: &NewSession, mark: &Mark) -> Result<Script, CreateProblem> {
    check_name(&new.name).map_err(CreateProblem::BadName)?;
    // A script cannot have it, and without it this would be another folder.
    if new.folder.contains('\0') {
        return Err(CreateProblem::NoFolder);
    }
    let n = mark.as_str();
    let name = sh(&argument(&no_format(&new.name)));
    let folder = sh(&new.folder);
    let command: String = new.command.chars().filter(|c| !c.is_control()).collect();
    let typed = |text| {
        let text = sh(&argument(text));
        format!(r" \; send-keys -l -- {text} \; send-keys Enter")
    };
    let typing = match command.as_str() {
        "" => String::new(),
        "codex" => typed(CODEX),
        text => typed(text),
    };
    let (errors_begin, errors_end) = (mark.errors_begin("R"), mark.errors_end());
    let body = format!(
        "if [ -z \"$LANG$LC_ALL$LC_CTYPE\" ] &&\n\
         [ \"$(LC_ALL=C.UTF-8 locale charmap 2>/dev/null </dev/null)\" = UTF-8 ]\n\
         then LC_CTYPE=C.UTF-8; export LC_CTYPE; fi\n\
         d={folder}\n\
         case $d in\n\
         ''|'~') d=$HOME;;\n\
         '~/'*) d=$HOME/${{d#??}};;\n\
         /*) ;;\n\
         *) d=$HOME/$d;;\n\
         esac\n\
         cd -- \"$d\" 2>/dev/null || {{ echo {n}NOFOLDER; exit 0; }}\n\
         {errors_begin}\n\
         tmux -u new-session -d -P \
         -F '{n}<#{{pid}}{n}#{{start_time}}{n}#{{session_id}}{n}#{{session_created}}{n}>' \
         -s {name} \\; set-option destroy-unattached off{typing} </dev/null\n\
         echo \"{n}R$?\"\n\
         {errors_end}"
    );
    Ok(Script::new(mark, &body))
}

/// A printed session is there, whatever else went wrong.
pub fn read(mark: &Mark, stdout: &[u8], stderr: &[u8]) -> Result<Created, CreateProblem> {
    let n = mark.as_str();
    let text = String::from_utf8_lossy(stdout);
    let errors = String::from_utf8_lossy(stderr);
    let Some(mut parts) = mark.parts(&text) else {
        // The account may have no shell. Then the reason is not an error for the server.
        let reason = reason(&errors).or_else(|| reason(&text));
        return Err(match reason {
            // With a mark there the script did run.
            Some(reason) if !errors.contains(n) => CreateProblem::Refused(reason),
            _ => CreateProblem::Unknown,
        });
    };
    let (mut printed, mut session, mut status) = (false, None, None);
    while let Some(part) = parts.next() {
        match part {
            "NOTMUX\n" => return Err(CreateProblem::NoTmux),
            "NOFOLDER\n" => return Err(CreateProblem::NoFolder),
            _ => {}
        }
        if let Some(first) = part.strip_prefix('<') {
            printed = true;
            // Without the end of the line a number may be cut.
            session = key(first, &mut parts).filter(|_| parts.next() == Some(">\n"));
        }
        status = status.or(line(part, "R"));
    }
    if let Some(key) = session {
        let incomplete = status != Some("0");
        return Ok(Created { key, incomplete });
    }
    let failed = !printed && matches!(status.and_then(number::<u32>), Some(1..));
    let Some(errors) = mark.errors(&errors, "R").filter(|_| failed) else {
        return Err(CreateProblem::Unknown);
    };
    let reason = reason(errors).unwrap_or_default();
    Err(match reason.as_str() {
        text if text.starts_with("duplicate session: ") => CreateProblem::NameTaken,
        // A session that it has still created is gone with it.
        "server exited unexpectedly" => CreateProblem::TmuxEnded,
        _ => CreateProblem::Refused(reason),
    })
}

/// The last line that says something.
fn reason(text: &str) -> Option<String> {
    let line = text.lines().rfind(|line| !line.trim().is_empty())?;
    Some(line.trim().chars().take(MAX_REASON).collect())
}
