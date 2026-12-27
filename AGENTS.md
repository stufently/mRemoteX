# mRemoteX

Native SSH connection manager for Windows 10 (1809 or newer) and 11 (x64) with an mRemoteNG-like
layout. The goal is to show the state of remote AI agents in the connection tree.

State: stage 0, the prototype, passed the memory and flood limits on a real Windows 11 x64, and
the GPUI stack stays: [docs/prototype-gate.md](docs/prototype-gate.md). Stage 1, the connection
manager, is written. What a person still has to see on a real Windows:
[docs/stage1-check.md](docs/stage1-check.md). A new feature adds its line there.

- Product spec: [docs/superpowers/specs/2026-12-24-mremotex-v1-design.md](docs/superpowers/specs/2026-12-24-mremotex-v1-design.md)
- Plans of the stages: [docs/superpowers/plans](docs/superpowers/plans)
- History of changes: [CHANGELOG.md](CHANGELOG.md)

## Crates

| Crate | Responsibility | Knows about the GUI |
|---|---|---|
| `crates/mrx-core` | tree of folders, servers and `NodeKind::Foreign` (kept, but never connected to), inherited settings, commands | no |
| `crates/mrx-import` | reads the files of other programs into a list for `mrx-core`; never writes | no |
| `crates/mrx-store` | encrypted file, JSON files, writing that survives a crash | no |
| `crates/mrx-term` | terminal model, screen snapshots, input encoding | no |
| `crates/mrx-ssh` | host keys, authentication, connection and PTY | no |
| `crates/mrx-local` | shells of this computer in a pseudo terminal | no |
| `crates/mrx-app` | the window; builds the `mRemoteX` binary | yes |

Where to look:

- `mrx-core/src`: `command.rs` alone changes connections (`Document::apply`, `take_back`), `login.rs`
  decides when a saved password or key needs a question, `import.rs` is a list to import and its plan
  (both by `command/edit/import.rs`), `props.rs` resolves inherited settings, `tree.rs` has the nodes,
  `origin.rs` their source, `address.rs` reads names, `document.rs` is what is saved, `debug.rs` hides names.
- `mrx-import/src`: `mremoteng.rs` reads `confCons.xml`, `ssh_config.rs` the config of OpenSSH: only
  its `include.rs` opens files, and nothing is ever run. A bad entry becomes a `Note`: `mrx-core`
  refuses a list with one bad value. `scripts/confcons_vectors.py` makes the files in `tests/data`.
- `mrx-store/src`: `container.rs` is the encrypted file, with `container/key.rs` (master password)
  and `container/header.rs`; `files.rs` has the names, versions and JSON of the data files, and
  `files/upgrade.rs` the copy `<name>.v1` that the first save after an upgrade makes: every new
  way to write must call `Store::keep_old_file` first; `disk.rs` has the rules of writing
  (`replace`, `finish`), `disk/real.rs` the folder and `disk/failing.rs` a disk for tests that
  stops, fails and loses renames. Never write a data file in another way. `store.rs` is the way in
  for the window: `open` and `Store::save`, with
  `store/{open,read,load,save,seal,outside,recovery}.rs`; `lock.rs` keeps a second copy of the
  program out, `protect.rs` is the protection of the key by the system and `dpapi.rs` the one of
  Windows. `master.rs` is the master password: `master/{turn_on,change,turn_off}.rs` (the order of
  their steps keeps the data), `master/unlock.rs`, `master/resolve.rs` (open files that the vault
  does not know), `master/start_over.rs`, `master/vault.rs` (saving); `leftovers.rs` finds what can be
  read next to a vault: before the right password never read as data, moved or erased. With consent
  a file goes only as a `ShownFile`: name and sum. `settings.rs` is `settings.json`: always open, so
  nothing in it about a server, user or folder; the one file without `replace` and a copy.
- `mrx-term/src`: `stream.rs` prepares raw output for the parser, `model.rs` keeps the terminal,
  `selection.rs` selects its text, `screen.rs` takes snapshots, `input.rs` encodes keys and pastes, `mouse.rs` the mouse.
- `mrx-ssh/src`: `session.rs` runs a session from start to end with `transport.rs` (TCP, key
  exchange), `hostkey.rs`, `auth.rs` (order of the methods; `auth/keyboard.rs` has the questions of
  the server) and `shell.rs` (PTY); `login.rs` asks the user, `error.rs` has the texts that are safe
  to show, and `visible.rs` cleans what the server writes. While the server waits for an answer
  russh reads nothing: `transport/stream.rs` watches the connection. `HostKeyStore` alone owns the
  trusted keys and saves them through `KnownHostsFile`: nobody else sends `Part::KnownHosts`.
- `mrx-local/src`: `shells.rs` finds the shells and `wsl.rs` asks WSL; `session.rs` runs a shell on
  a thread of its own. `session/unix.rs` uses `alacritty_terminal` and is only for tests.
  `session/windows.rs` starts the console itself, because the library never closes its handles. Only
  the thread of `console.rs` closes the console, while another one reads: before Windows 11 24H2
  closing hangs otherwise.
- `mrx-app/src`: `main_window.rs` joins `connect_form.rs` (quick connections), `tabs.rs`,
  `session_tab.rs`, `host_keys.rs` and `load_test.rs`; `terminal_view.rs` draws and takes input. In
  `terminal_view/`: `frame.rs` (size, drawn copy), `render.rs`, `paint.rs`, `blocks.rs` (block
  elements), `keys.rs`, `ime.rs`, `mouse.rs`, `selection.rs`, `wheel.rs`, `paste.rs`. Copy text only
  with `clipboard.rs`. `input_order.rs` keeps typed letters before the next key (a message hook on
  Windows); `memory.rs`, `system.rs` and `fatal.rs` talk to the system. `system/dll_search.rs` lets
  only DLLs from System32 in: the first line of `main`, keep it there. `system/data_dir.rs` chooses
  the data folder, `start.rs` opens it and `saver.rs` owns the `Store` on one thread, also while it
  is locked or waits for an answer (`saver/folder.rs`): save only through `Saver`. `unlock.rs` is
  the window before the data is open: the master password and questions about files, as plain data
  (`unlock/question.rs`); it shows no name of a server. `workspace.rs` has the open document: change
  it only with `Workspace::run`, which also saves. `main_window/stage.rs` switches from one to the
  other, `main_window/closing.rs` waits for the last save. `tree_view.rs` is the tree and
  `properties.rs` what is under it; `main_window/connections.rs` does what they ask for.
  `main_window/connect.rs` makes a request from the document of now, for every connection anew; only
  `start_session` begins one. `logins.rs` brings the questions of a login to `login_dialog.rs`,
  `login_target.rs` decides whether a typed password may still be saved, `main_window/logged_in.rs`
  does it. `local_shells.rs` finds the shells of this computer, and only `main_window/shells.rs`
  starts one: a program never comes from a file. `main_window/restore.rs` opens the tabs again;
  `workspace/session.rs` saves them in silence. A change by a person goes through `changes.rs`,
  which asks before a saved password gets another login. `import.rs` imports: it reads on a thread
  of its own, `import/keys.rs` gives folders a key, `workspace/take_back.rs` undoes an unsaved one.
  A question goes through `question.rs`: its first button changes nothing. `password_clipboard.rs`
  and `workspace/copying.rs` are the only way of a saved password to the clipboard. Close the window
  only with `MainWindow::try_to_close`, or `leave` to lose changes: both clear it. Read the settings
  with `settings::current`, change them with `settings::change`. `settings/place.rs` is the place of
  the window, `settings/master.rs` the dialogs of the master password; `workspace/master.rs` and
  `saver/master.rs` carry it out. A new saved part of the document belongs into
  `Workspace::saved_first`. `instance.rs` shows the window of a running copy. `visible.rs` makes
  text from outside safe to show, `readable.rs` is for what a screen reader must find,
  `check_box.rs` for check boxes, `choose_file.rs` for files, `test_program.rs` for processes.

After `TerminalModel::resize`, call `free_unused` once the size stays: the terminal library keeps up
to twice the memory. `MainWindow` does this for all tabs.

Dependency versions are exact and live in `[workspace.dependencies]` of the root `Cargo.toml`. The
toolchain is pinned in `rust-toolchain.toml`; the image tag in `scripts/test-linux.sh` must match
it.

## Checks

- `scripts/test-linux.sh`: tests of the license check, formatting for the whole workspace, clippy
  and tests for all crates except `mrx-app`. Needs only Docker. Caches stay in `target/`.
- The same script starts the sshd servers of `tests/fixture` for the tests marked `#[ignore = "needs
  tests/fixture"]`; those of `mrx-import` compare with the real `ssh -G`. Keys and passwords are
  made for each run, no port is published, everything is removed.
- `mrx-app` needs GUI system libraries, so the script does not build it. The `windows` CI job runs
  clippy and all tests and builds the exe; `local-shells-windows-2022` tests only `mrx-local`.
- The exe has the C runtime inside (`.cargo/config.toml`). `scripts/check-imports.ps1` fails in CI
  if the exe needs a DLL that Windows 10 does not have. The same file tells the linker that DLLs
  come only from System32; `scripts/check-dll-search.ps1` checks this by starting the exe with
  foreign DLLs next to it.
- The `licenses` CI job runs cargo-deny with `deny.toml`: licenses, sources (only crates.io) and
  advisories. A new advisory can turn it red without a change here: update the crate, or add the
  advisory to `deny.toml` with a reason.
- The same job runs `scripts/third-party-licenses.py` (cargo-about, `about.toml`) for the license
  file in the ZIP. It fails if a license has no text: add the text to `licenses/` or a checksum to
  `about.toml`. Both license lists must be the same. Every file in `licenses/` has its SHA-256 in
  `scripts/license_files.py`. Copyright comments in the sources of a crate are printed. A comment
  that points to a license file missing in the package, a license that is not permissive or an SPDX
  identifier that `deny.toml` does not allow stops the build. Read the file, then record the
  decision and its reason in `scripts/reviewed_sources.py`, which also repeats the list of
  `deny.toml`.
- CI runs on every push. The `package` job makes the artifact `mRemoteX-windows-x64.zip` out of
  `mRemoteX.exe`, `LICENSE` and `THIRD-PARTY-LICENSES.html`, if `windows` and `licenses` pass.
- Test release: push the tag `v<version in Cargo.toml>-test.N`. When CI is green, it publishes its
  ZIP as a pre-release. A published tag is never reused: take the next N.

## Rules

- Install nothing on the development host. Build and test in Docker as the current non-root user.
- No Electron, no WebView, and no SSH protocol or terminal parser of our own.
- Do not copy code, test files or icons from mRemoteNG, muxel or Oryxis. Code from MyXterm
  (Apache-2.0) and agterm (MIT) is allowed with attribution.
- Dependency licenses: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0. Review any other permissive license
  and add it to `deny.toml` with an explanation. GPL, LGPL, AGPL or an unknown license: stop and ask
  the owner.
- The interface is in English. All its strings are in `crates/mrx-app/src/strings.rs` and
  `strings/`, by topic.
- Secrets never appear in logs, `Debug` output, error texts or panics. A new event, error or data
  file belongs into the test `no_secret_leaves_the_program` (`main_window/tests/leaks.rs`).
- Memory budget: 10 tabs of 120 columns with 10,000 lines of scrollback take at most 500 MB of
  Private Bytes.
- GitHub Actions are pinned by commit SHA with the version in a comment.
- The repository is public: no private host names, addresses, emails or local paths in committed
  files.
- Commits: at most 50 characters, imperative mood, no signatures or attribution.
