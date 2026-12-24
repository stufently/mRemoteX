//! SSH connections and PTY sessions. This crate knows nothing about the GUI.

// Keeps the pinned dependency in the CI build and license check until the
// session code uses it.
use russh as _;
