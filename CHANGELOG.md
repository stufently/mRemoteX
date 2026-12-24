# Changelog

## Unreleased

### Added

- 2026-12-24: Cargo workspace with `mrx-term`, `mrx-ssh` and `mrx-app`, an empty
  application window, Linux checks in Docker, and CI that builds the Windows ZIP
  and checks dependency licenses.

### Fixed

- 2026-12-24: If the window cannot open, the application shows an error and exits
  with code 1 instead of staying alive invisibly. A panic also shows a message.
