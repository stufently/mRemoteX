# mRemoteX

Native SSH connection manager for Windows 10 (1809 or newer) and 11 (x64) with an mRemoteNG-like
layout. The goal is to show the state of remote AI agents in the connection tree.

State: stage 0, the prototype, passed the memory and flood limits on a real Windows 11 x64, and
the GPUI stack stays: [docs/prototype-gate.md](docs/prototype-gate.md). Stage 1, the connection
manager, stage 2, the import from mRemoteNG and the config of OpenSSH, stage 3, the sessions of tmux,
and stage 4, the states of AI agents, are written. What a person still has to see on a real Windows:
[docs/stage1-check.md](docs/stage1-check.md), [docs/stage2-check.md](docs/stage2-check.md),
[docs/stage3-check.md](docs/stage3-check.md) and [docs/stage4-check.md](docs/stage4-check.md). A new
feature adds its line there, and commands of tmux in these lists never touch the sessions of others:
`kill-session -t '=name'`, no `-g`.

- Product spec: [docs/superpowers/specs/2026-12-24-mremotex-v1-design.md](docs/superpowers/specs/2026-12-24-mremotex-v1-design.md)
- Plans of the stages: [docs/superpowers/plans](docs/superpowers/plans)
- History of changes: [CHANGELOG.md](CHANGELOG.md)

## Crates

| Crate | Responsibility | Knows about the GUI |
|---|---|---|
| `crates/mrx-core` | tree of folders, servers and `NodeKind::Foreign` (kept, but never connected to), inherited settings, commands | no |
| `crates/mrx-agent` | states of the AI agents, the rules by which they change, without a clock, what agents tell their terminal; the script and the events of their hooks | no |
| `crates/mrx-agent-setup` | the search for agents on a server, the change of their settings, the scripts that write them; whoever calls it runs them | no |
| `crates/mrx-import` | reads the files of other programs into a list for `mrx-core`; never writes | no |
| `crates/mrx-store` | encrypted file, JSON files, writing that survives a crash | no |
| `crates/mrx-term` | terminal model, screen snapshots, input encoding | no |
| `crates/mrx-ssh` | host keys, authentication, connection and PTY | no |
| `crates/mrx-tmux` | commands of tmux, the reading of its answers, also about the agents in the panes, when to ask and to connect again; whoever calls it runs them and has the clock | no |
| `crates/mrx-local` | shells of this computer in a pseudo terminal | no |
| `crates/mrx-app` | the window; builds the `mRemoteX` binary | yes |

Before you change a crate, read its part of [docs/code-map.md](docs/code-map.md): where things are,
and which code alone may save a file, change the document, start a session or use the clipboard. A
new module or rule of this kind adds its line there.

Dependency versions are exact and live in `[workspace.dependencies]` of the root `Cargo.toml`. The
toolchain is pinned in `rust-toolchain.toml`; the image tag in `scripts/test-linux.sh` must match
it.

## Checks

- A push is checked in at most five minutes. A new test that takes more than 5 seconds says why in a comment.
- `scripts/test-linux.sh`: everything that works on Linux, in under five minutes. Needs only Docker.
  Caches stay in `target/`. The CI has a job for each of its parts, and `scripts/test-linux.sh <part>` runs one:
  `lint` (the tests of the scripts, formatting, clippy without `mrx-app`), `agents`, `setup`, `crates`, `window` (`mrx-app`).
- `agents`, `setup` and `crates` start the sshd servers of `tests/fixture`, with five versions of tmux, for the
  tests marked `#[ignore = "needs tests/fixture"]`; those of `mrx-import` compare with the real
  `ssh -G`. Keys and passwords are made for each run, no port is published, everything is removed.
- `scripts/check-agents.sh [current|oldest] [agent ...]`: the real agents with our hooks and a server
  that plays the model. By hand, not in the CI, after a change of `crates/mrx-agent/src/hook` or
  `crates/mrx-agent-setup/src/edit` and before you raise a version in it. It needs no key and gets no network; never give it any.
- On Windows the CI runs clippy (`windows-lint`) and what can differ there (`windows`); which tests run
  where, and when the exe is built, is in [docs/ci.md](docs/ci.md). `local-shells-windows-2022` tests only `mrx-local`.
- Before you change the CI, the packaging, a dependency or the license lists, read
  [docs/ci.md](docs/ci.md). It also says what to do if `licenses` or a check of the exe is red.
- Test release: push the tag `v<version in Cargo.toml>-test.N`. When CI is green, it publishes its
  ZIP as a pre-release. A published tag is never reused: take the next N. The tag `v<version>` alone
  publishes the full release for everybody: only after an explicit yes of the owner.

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
