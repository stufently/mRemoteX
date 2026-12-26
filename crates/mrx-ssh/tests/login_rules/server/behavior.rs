//! What the server can be told to do.

#[derive(Clone, Copy)]
pub enum Behavior {
    /// Keyboard-interactive only, with these prompts (text, echo) in turn.
    Asks(&'static [(&'static str, bool)]),
    /// Keyboard-interactive only, with all these prompts at once and texts that try to
    /// deceive the user.
    AsksAtOnce(&'static [(&'static str, bool)]),
    /// Keyboard-interactive only, with these rounds in turn. Then the login works.
    AsksInGroups(&'static [Round]),
    /// The password is right, but the server also wants the answers to these prompts.
    PasswordIsHalf(&'static [(&'static str, bool)]),
    /// Any password is refused alone. Keyboard-interactive has these prompts.
    PasswordNeverAlone(&'static [(&'static str, bool)]),
    /// A key is right, but the server also wants the password.
    KeyIsHalf,
    /// A key is right, but the server also wants the host to log in.
    KeyIsNotEnough,
    /// The connection breaks when the password comes.
    HangsUp,
    /// Login works. The shell writes this and the connection breaks.
    Drops(&'static str),
    /// Login works. The shell reports status 7, writes this and ends.
    StatusFirst(&'static str),
    /// Login works. The shell reports status 7 and writes these one by one, with
    /// SLOW_OUTPUT before each. The channel stays open.
    StatusWithoutClose(&'static [&'static str]),
    /// Login works. A signal ends the shell. The channel stays open.
    SignalWithoutClose,
    /// Login works. The shell writes this and ends with status 7, or by a signal,
    /// before it is confirmed. The channel stays open.
    EndsEarly(&'static str, Option<u32>),
    /// Login works. The shell reports status 7. The channel stays open, and
    /// messages without output keep coming.
    StatusThenNoise,
    /// Login works. The shell writes this many bytes before it is confirmed.
    WritesEarly(usize),
    /// Never answers a login request.
    Stalls,
    /// Asks for a code and says nothing after the answer.
    StallsAfterCode,
}

#[derive(Clone, Copy)]
pub enum Round {
    /// These prompts (text, echo) at once.
    Ask(&'static [(&'static str, bool)]),
    /// The answers were wrong. The client may begin again.
    Refuse,
}
