//! Puts the lines of all files into one list.

use std::path::Path;

use super::config::{Block, Config, Scope, takes_one};
use super::glob::has_wildcard;
use super::include::{Files, ReadError};
use super::lines::{Line, line};
use super::{Machine, SshConfigError};

const MAX_DEPTH: usize = 16;
/// Different settings that are named. There are about a hundred.
const MAX_OTHERS: usize = 200;
const MAX_OTHER_BYTES: usize = 64;

pub(super) fn read(path: &Path, machine: &Machine) -> Result<Config, SshConfigError> {
    let mut files = Files::new(machine);
    let bytes = files.read(path)?.ok_or(SshConfigError::Unreadable)?;
    let config = Config::default();
    let mut reader = Reader { files, config };
    reader.file(&bytes, 0, None)?;
    Ok(reader.config)
}

struct Reader<'a> {
    files: Files<'a>,
    config: Config,
}

impl Reader<'_> {
    /// `outside`: the scope of the `Include`.
    fn file(
        &mut self,
        bytes: &[u8],
        depth: usize,
        outside: Option<usize>,
    ) -> Result<(), SshConfigError> {
        // `ssh` refuses the mark, but the editors of Windows write it.
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let mut scope = outside;
        // After a `Match` that is not for all.
        let mut is_skipped = false;
        self.begin(scope);
        for (number, text) in (1..).zip(bytes.split(|&byte| byte == b'\n')) {
            let damaged = SshConfigError::Damaged { line: number };
            // A sign that is not UTF-8 becomes U+FFFD. It does no harm in a comment.
            let line = line(&String::from_utf8_lossy(text)).map_err(|_| damaged)?;
            let Some(line) = line else {
                continue;
            };
            match &*line.keyword {
                "host" => {
                    if line.args.iter().any(String::is_empty) {
                        return Err(damaged);
                    }
                    is_skipped = false;
                    scope = Some(self.scope(outside, line.args));
                    self.begin(scope);
                }
                "match" => {
                    let first = line.args.first().ok_or(damaged)?;
                    is_skipped = !(first.eq_ignore_ascii_case("all") && line.args.len() == 1);
                    if is_skipped {
                        self.other(&line.spelling);
                    }
                    scope = outside;
                    self.begin(scope);
                }
                "include" => {
                    if line.args.iter().any(String::is_empty) {
                        return Err(damaged);
                    }
                    if !is_skipped {
                        for path in &line.args {
                            self.include(path, depth, scope, damaged)?;
                        }
                        self.begin(scope);
                    }
                }
                _ => {
                    let has_one = line.args.first().is_some_and(|arg| !arg.is_empty());
                    let is_good = match &*line.keyword {
                        "proxyjump" => !line.args.is_empty(),
                        keyword => !takes_one(keyword) || (has_one && line.args.len() == 1),
                    };
                    if !is_good {
                        return Err(damaged);
                    }
                    if !is_skipped {
                        self.setting(&line);
                    }
                }
            }
        }
        Ok(())
    }

    fn include(
        &mut self,
        text: &str,
        depth: usize,
        scope: Option<usize>,
        damaged: SshConfigError,
    ) -> Result<(), SshConfigError> {
        let Ok(found) = self.files.paths(text) else {
            self.config.refused.push(text.to_owned());
            return Ok(());
        };
        let mut is_refused = !found.is_complete;
        for path in found.paths {
            let bytes = match self.files.read(Path::new(&path)) {
                Ok(Some(bytes)) => bytes,
                Ok(None) => continue,
                Err(ReadError::Refused) => {
                    is_refused = true;
                    continue;
                }
                Err(ReadError::TooBig) => return Err(SshConfigError::TooBig),
            };
            if depth == MAX_DEPTH {
                return Err(SshConfigError::TooDeep);
            }
            let result = self.file(&bytes, depth + 1, scope);
            result.map_err(|error| match error {
                SshConfigError::Damaged { .. } => damaged,
                other => other,
            })?;
        }
        if is_refused {
            self.config.refused.push(text.to_owned());
        }
        Ok(())
    }

    fn begin(&mut self, scope: Option<usize>) {
        let block = Block {
            scope,
            ..Block::default()
        };
        self.config.blocks.push(block);
    }

    fn scope(&mut self, parent: Option<usize>, args: Vec<String>) -> usize {
        let mut scope = Scope {
            parent,
            ..Scope::default()
        };
        for arg in args {
            if let Some(name) = arg.strip_prefix('!') {
                scope.negated.push(name.to_owned());
            } else if has_wildcard(&arg) {
                scope.patterns.push(arg);
            } else {
                self.config.names.push(arg.clone());
                scope.names.push(arg);
            }
        }
        self.config.scopes.push(scope);
        self.config.scopes.len() - 1
    }

    fn setting(&mut self, line: &Line) {
        let block = self.config.blocks.last_mut();
        if !block.is_some_and(|block| block.take(line)) {
            self.other(&line.spelling);
        }
    }

    fn other(&mut self, spelling: &str) {
        let others = &mut self.config.others;
        let is_same = |(name, _): &&mut (String, usize)| name.eq_ignore_ascii_case(spelling);
        if let Some((_, times)) = others.iter_mut().find(is_same) {
            *times += 1;
        } else if others.len() < MAX_OTHERS && spelling.len() <= MAX_OTHER_BYTES {
            others.push((spelling.to_owned(), 1));
        }
    }
}
