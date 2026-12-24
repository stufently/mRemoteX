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
- 2026-12-24: SSH sessions in `mrx-ssh`: login with a private key (OpenSSH, PEM,
  PuTTY), a password or a keyboard-interactive password, a question about an
  unknown host key, a shell in a PTY. The password is sent at most once. Servers
  that ask for a one-time code are not supported yet. `scripts/test-linux.sh`
  tests this with real sshd servers in Docker.
- 2026-12-24: Terminal view in `mrx-app`: draws text, colors, wide characters and
  the cursor at most 60 times per second and only after a change, sends keys and
  composed text (IME), scrolls with the wheel, pastes with Ctrl+Shift+V or the
  right button. A paste that a shell would run at once is confirmed first. Ctrl
  and Alt shortcuts work in a Russian layout.
- 2026-12-24: Connect form, tabs and load test in `mrx-app`: login with a password
  or a key file, one or ten tabs at once, Ctrl+Tab. An unknown host key is a
  question with "no" as the default; a changed key is shown with both fingerprints
  and refused. Keys are kept in `%APPDATA%\mRemoteX\known_hosts.json`. The status
  bar shows the memory in use. "Load test" fills the scrollback or floods a tab;
  "Copy report" copies the measurements, without addresses and user names.
- 2026-12-24: Checklist for the prototype on a real Windows: `docs/prototype-gate.md`.

### Fixed

- 2026-12-24: If the window cannot open, the application shows an error and exits
  with code 1 instead of staying alive invisibly. A panic also shows a message.
- 2026-12-24: More than 64 KB of output before the server confirms the shell ends
  the session with an error instead of filling the memory.
- 2026-12-24: A server can no longer hold the terminal for seconds by repeating a
  character (REP) millions of times, or fill the memory by repeating a combining
  mark. Output goes to the terminal in pieces of at most 16 KB.
