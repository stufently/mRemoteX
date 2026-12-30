//! What a log may say about a server.

use std::fmt;

use super::{Content, FileFound, Found, FoundAgent, Place, Program};

/// Paths are nobody's business, and the text least of all.
impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Place ({:?})", self.agent)
    }
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Program ({:?})", self.version)
    }
}

impl fmt::Debug for FoundAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (agent, program) = (self.agent, &self.program);
        write!(
            f,
            "{agent:?} ({program:?}, {:?}, {:?})",
            self.file, self.warnings
        )
    }
}

impl fmt::Debug for FileFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileFound ({:?}, link: {})", self.content, self.is_link)
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text ({} bytes)", text.len()),
            Self::Missing => f.write_str("Missing"),
            Self::Shared(_) => f.write_str("Shared"),
            Self::TooLarge => f.write_str("TooLarge"),
            Self::BrokenLink => f.write_str("BrokenLink"),
            Self::NotPlain => f.write_str("NotPlain"),
        }
    }
}

impl fmt::Debug for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Found ({:?}, {:?})", self.script, self.agents)
    }
}
