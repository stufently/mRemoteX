//! What the search has printed: values behind the mark and a letter.

use mrx_agent::hook::script;
use mrx_core::Agent;
use mrx_tmux::Mark;
use zeroize::Zeroizing;

use super::parts::{problem, split};
use super::{Content, Found, FoundAgent, Program, ScriptFound, SetupProblem, name};
use crate::Installed;
use crate::edit::{Warning, revision};

const AGENTS: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];
/// The answer can have keys of the person, so it is taken and wiped.
pub fn read(mark: &Mark, stdout: Zeroizing<Vec<u8>>) -> Result<Found, SetupProblem> {
    let mut parts = split(&stdout, mark.as_str().as_bytes());
    let begin = parts.iter().position(|part| *part == b"BEGIN\n");
    let end = parts.iter().position(|part| *part == b"END\n");
    let (Some(begin), Some(end)) = (begin, end) else {
        return Err(SetupProblem::NoAnswer);
    };
    if begin >= end {
        return Err(SetupProblem::NoAnswer);
    }
    parts.truncate(end);
    let mut reader = Reader::default();
    for part in &parts[begin + 1..] {
        let Some((letter, value)) = part.split_first() else {
            continue;
        };
        if *letter == b'U' {
            return Err(problem(value));
        }
        reader.take(*letter, value);
    }
    reader.end()
}

/// What the values belong to that come next.
#[derive(Clone, Copy, Default)]
enum About {
    #[default]
    Nothing,
    Program,
    Script,
    Agent,
}

#[derive(Default)]
struct Reader {
    about: About,
    home: Option<String>,
    programs: Vec<(Agent, Program)>,
    script: Option<ScriptFound>,
    agents: Vec<FoundAgent>,
    /// A path that is not text. Its folder cannot be shown and is left out.
    is_strange: bool,
}

impl Reader {
    fn take(&mut self, letter: u8, value: &[u8]) {
        match letter {
            b'V' | b'P' => {
                self.close();
                let known = AGENTS.into_iter();
                let agent = known
                    .into_iter()
                    .find(|agent| name(*agent).as_bytes() == value);
                self.about = match agent {
                    None => About::Nothing,
                    Some(agent) if letter == b'V' => {
                        self.programs.push((agent, Program::default()));
                        About::Program
                    }
                    Some(agent) => {
                        self.agents.push(FoundAgent::new(agent));
                        About::Agent
                    }
                };
                return;
            }
            b'S' => {
                self.close();
                self.about = About::Script;
                self.script = Some(ScriptFound::Foreign);
                return;
            }
            b'H' => {
                self.home = std::str::from_utf8(value).ok().map(str::to_owned);
                return;
            }
            _ => {}
        }
        match self.about {
            About::Nothing => {}
            About::Program => self.program(letter, value),
            About::Script => self.script(letter, value),
            About::Agent => self.agent(letter, value),
        }
    }

    fn program(&mut self, letter: u8, value: &[u8]) {
        let Some((_, program)) = self.programs.last_mut() else {
            return;
        };
        let text = String::from_utf8_lossy(value);
        match letter {
            b'p' => program.path = text.into_owned(),
            b'v' => program.version = Installed::read(&text),
            _ => {}
        }
    }

    fn script(&mut self, letter: u8, value: &[u8]) {
        match (letter, value) {
            (b'k', b"missing") => self.script = Some(ScriptFound::Missing),
            (b'c', _) => {
                let revision = revision(value, "# mRemoteX, revision ");
                self.script = Some(match revision {
                    None => ScriptFound::Foreign,
                    Some(_) if value == script::TEXT.as_bytes() => ScriptFound::Current,
                    Some(revision) if revision > script::REVISION => ScriptFound::Current,
                    Some(_) => ScriptFound::Old,
                });
            }
            _ => {}
        }
    }

    fn agent(&mut self, letter: u8, value: &[u8]) {
        let Some(found) = self.agents.last_mut() else {
            return;
        };
        let file = &mut found.file;
        let path = || match std::str::from_utf8(value) {
            Ok(path) if !path.chars().any(char::is_control) => Some(path.to_owned()),
            _ => None,
        };
        let mut set = |place: &mut String| match path() {
            Some(path) => *place = path,
            None => self.is_strange = true,
        };
        match (letter, value) {
            (b'f', _) => set(&mut found.folder),
            (b'n', _) => set(&mut file.path),
            (b'r', _) => set(&mut file.real),
            (b'l', _) => file.is_link = true,
            (b'c', _) => file.content = Content::Text(Zeroizing::new(value.to_vec())),
            (b's', _) => file.content = Content::Shared(path().unwrap_or_default()),
            (b'k', b"missing") => file.content = Content::Missing,
            (b'k', b"large") => file.content = Content::TooLarge,
            (b'k', b"broken") => file.content = Content::BrokenLink,
            (b'w', b"off") => found.warnings.push(Warning::HooksOff),
            (b'w', b"managed") => found.warnings.push(Warning::OnlyManagedHooks),
            (b'w', b"inline") => found.warnings.push(Warning::TwoPlaces),
            _ => {}
        }
    }

    fn close(&mut self) {
        if std::mem::take(&mut self.is_strange) {
            self.agents.pop();
        }
    }

    fn end(mut self) -> Result<Found, SetupProblem> {
        self.close();
        let script = self.script.ok_or(SetupProblem::NoAnswer)?;
        for found in &mut self.agents {
            let programs = self.programs.iter();
            let programs = programs.filter(|(agent, _)| *agent == found.agent);
            // One without a version is the first: nobody knows how old it is.
            let oldest = programs.min_by_key(|(_, program)| {
                let version = program.version;
                version.map(|found| (found.version, !found.is_preview))
            });
            found.program = oldest.map(|(_, program)| program.clone());
        }
        Ok(Found {
            home: self.home,
            script,
            agents: self.agents,
        })
    }
}
