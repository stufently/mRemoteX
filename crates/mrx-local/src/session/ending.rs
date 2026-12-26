//! The end of a pseudo terminal. It must not block for ever, whatever the shell does.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(super) use unix::Ending;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(super) use windows::Ending;
