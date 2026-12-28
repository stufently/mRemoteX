//! What runs on the server.

use std::fmt;

use crate::Mark;

/// The login shell can be fish or tcsh, so it only starts `/bin/sh`, which reads the script.
const SHELL: &str = "/bin/sh";
/// A command over SSH does not get the PATH of a terminal.
pub(crate) const PATH: &str =
    r#"PATH="$PATH:/usr/local/bin:/opt/homebrew/bin:$HOME/.local/bin"; export PATH"#;

#[derive(Clone, PartialEq, Eq)]
pub struct Script {
    pub command: &'static str,
    pub stdin: Vec<u8>,
}

impl Script {
    pub(crate) fn new(mark: &Mark, body: &str) -> Self {
        let n = mark.as_str();
        let text = format!(
            "{PATH}\n\
             printf '%s\\n' {n}BEGIN\n\
             command -v tmux >/dev/null 2>&1 || {{ echo {n}NOTMUX; exit 0; }}\n\
             {body}\n\
             echo {n}END\n"
        );
        Self {
            command: SHELL,
            stdin: text.into_bytes(),
        }
    }
}

/// Without the text: it can have names that are nobody's business.
impl fmt::Debug for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Script ({} bytes)", self.stdin.len())
    }
}
