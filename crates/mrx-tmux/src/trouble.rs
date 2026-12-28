//! Why tmux did nothing. Its exit code is nearly always 1, so only the text tells.

pub(crate) enum Trouble {
    /// No server runs, or it has no session.
    Nothing,
    /// The socket of the server belongs to somebody else.
    NotAllowed,
}

/// The first line that tmux is known for. A login shell may have written others.
pub(crate) fn trouble(stderr: &[u8]) -> Option<Trouble> {
    let text = String::from_utf8_lossy(stderr);
    text.lines().find_map(|line| {
        let line = line.trim_end();
        let connecting = line.starts_with("error connecting to ");
        if line.starts_with("no server running on ")
            || line == "no current target"
            || connecting && line.ends_with("(No such file or directory)")
        {
            Some(Trouble::Nothing)
        } else if (connecting || line.starts_with("error creating "))
            && line.ends_with("(Permission denied)")
            || line.starts_with("directory ") && line.ends_with(" has unsafe permissions")
        {
            Some(Trouble::NotAllowed)
        } else {
            None
        }
    })
}
