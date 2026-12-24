# Changelog

## Unreleased

### Added

- 2026-12-24: Cargo workspace with `mrx-term`, `mrx-ssh` and `mrx-app`, an empty
  application window, Linux checks in Docker, and CI that builds the Windows ZIP
  and checks dependency licenses.
- 2026-12-24: Terminal model in `mrx-term`: parses server output, keeps the
  scrollback, answers terminal queries and gives screen snapshots for drawing.
  The server cannot access the clipboard (OSC 52 is off).
- 2026-12-24: Input encoding in `mrx-term`: keys as xterm sends them, Ctrl and
  Alt shortcuts by key and not by typed text, paste without control characters.
- 2026-12-24: Host key store in `mrx-ssh`: remembers the key of each server in a
  JSON file, reports a changed key with the old fingerprint and never replaces it.
  A damaged file is an error, not an empty list.

### Fixed

- 2026-12-24: If the window cannot open, the application shows an error and exits
  with code 1 instead of staying alive invisibly. A panic also shows a message.
