//! What runs on the server.

use std::fmt;

use crate::Mark;

/// The login shell can be fish or tcsh, so it only starts `/bin/sh`, which reads the script.
const SHELL: &str = "/bin/sh";
/// Takes the length of a script, the script and then whatever the script reads. A shell that gets its
/// script on the standard input can read far ahead of it, and `dd` reads not a byte too much. Every
/// login shell reads this line in the same way: it has no "!", no backslash and no other line.
const SHELL_WITH_DATA: &str =
    r#"exec /bin/sh -c 'IFS= read -r n; s=$(dd bs=1 count="$n" 2>/dev/null); eval "$s"'"#;
/// A command over SSH does not get the PATH of a terminal.
pub(crate) const PATH: &str =
    r#"PATH="$PATH:/usr/local/bin:/opt/homebrew/bin:$HOME/.local/bin"; export PATH"#;

/// What `/proc` has about a process: its name in `m`, and in `l` what follows it, from the state on.
pub(crate) const LAST: &str = r#"last() {
l=
{ while IFS= read -r x || [ -n "$x" ]; do l=$x; done </proc/$1/stat; } 2>/dev/null
m=${l%') '*}; m=${m#*'('}
l=${l##*') '}
}"#;

#[derive(Clone, PartialEq, Eq)]
pub struct Script {
    pub command: &'static str,
    pub stdin: Vec<u8>,
}

impl Script {
    pub(crate) fn new(mark: &Mark, body: &str) -> Self {
        let n = mark.as_str();
        let check = format!("command -v tmux >/dev/null 2>&1 || {{ echo {n}NOTMUX; exit 0; }}\n");
        Self::plain(mark, &[&check, body])
    }

    /// The same without a look for tmux. The parts stand one behind the other.
    pub fn plain(mark: &Mark, body: &[&str]) -> Self {
        let n = mark.as_str();
        let begin = format!("{PATH}\nprintf '%s\\n' {n}BEGIN\n");
        let end = format!("\necho {n}END\n");
        // In one piece: a text that grows leaves copies in the memory.
        let length: usize = body.iter().map(|part| part.len()).sum();
        let mut stdin = Vec::with_capacity(begin.len() + length + end.len());
        stdin.extend_from_slice(begin.as_bytes());
        for part in body {
            stdin.extend_from_slice(part.as_bytes());
        }
        stdin.extend_from_slice(end.as_bytes());
        Self {
            command: SHELL,
            stdin,
        }
    }

    /// The same script with bytes of any kind on its standard input.
    pub fn with_data(self, data: &[u8]) -> Self {
        let length = format!("{}\n", self.stdin.len());
        Self {
            command: SHELL_WITH_DATA,
            stdin: [length.as_bytes(), &self.stdin, data].concat(),
        }
    }
}

/// Without the text: it can have names that are nobody's business.
impl fmt::Debug for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Script ({} bytes)", self.stdin.len())
    }
}
