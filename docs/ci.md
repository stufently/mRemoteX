# CI and licenses

Read this before you change the CI, the packaging, a dependency or the license lists.

- The exe has the C runtime inside (`.cargo/config.toml`). `scripts/check-imports.ps1` fails in CI
  if the exe needs a DLL that Windows 10 does not have. The same file tells the linker that DLLs
  come only from System32; `scripts/check-dll-search.ps1` checks this by starting the exe with
  foreign DLLs next to it.
- The icon and the version of the exe are in `crates/mrx-app/windows`; `build.rs` puts them in, with
  the version from `Cargo.toml`. The manifest is that of GPUI: a second one stops the linker.
  `scripts/check-resources.ps1` fails in CI if the icon, the version or the manifest is not there. It
  reads the file, so it also runs with PowerShell in Docker. After a change of a drawing run
  `scripts/make-icon.sh` and look at the small sizes on a light and a dark background.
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
- CI runs on every push and for pull requests, there only with the right to read. Every push has all tests
  and both clippy jobs. The job `exe` builds the release and checks it, and `package` makes the artifact
  `mRemoteX-windows-x64.zip` out of `mRemoteX.exe`, `LICENSE` and `THIRD-PARTY-LICENSES.html`: both only on
  `main`, for a tag and by hand ("Run workflow").
- Five minutes for a push are the limit, so the jobs run beside each other and no test runs twice without a
  reason. `linux` runs the parts of `scripts/test-linux.sh`: the tests of agents and tmux see what
  the others do on the servers of a part, so their programs run one after the other, in parts of their own.
  Only `agents` starts the servers with other versions of tmux: to build them takes half a minute. Linux
  tests spend most of their time on starting programs (the coreutils of Ubuntu 26.04 take 3 to 10 ms, those
  of GNU 1 ms, so the fixture has both) and on the key of a master password (11 ms each, thousands of them).
  `windows` runs what can differ there: the program
  but for its tests of tmux, `mrx-local`, and the tests of `mrx-store`, `mrx-ssh` and `mrx-import` that
  write files, use DPAPI, sockets or the paths of Windows. A power loss (`crash`, two tests of `upgrade`)
  is a disk in memory, so Linux is enough. A new test program that has something of Windows, also only
  one test under `cfg(windows)`, needs its `--test` in `ci.yml` and its name in `ON_WINDOWS` of
  `scripts/parallel_tests.py`. The job fails if the programs are others or too few tests have run.
- On Windows `scripts/parallel_tests.py` first runs the programs of `mrx-local`, each alone: a real
  PowerShell does not start in time next to others. Then it runs two at a time.
- In `Cargo.toml` the crates that draw and encrypt are optimized also for tests: these take a third of the
  time so. `mrx-core`, too: a big import has a limit of time in its test. The checks for an overflow stay.
  Debug information is off in the CI and in the script.
- Measured on the runner and not worth it: `rust-lld` links the tests as fast as `link.exe`; "fat" LTO takes longer.
  UPX makes the program a fourth as large, but it starts in 0.84 s instead of 0.14 and takes 67 MB of private memory
  instead of 28.
- Caches: one for each job, without the crates of the workspace. `CARGO_HOME` must be outside of the
  workspace: rust-cache drops all crates that are inside. After a change of `[profile]` raise
  `RUST_CACHE_NUMBER`, or the crates are built again in every run. A cache of only some bytes in the log of
  a job, or "Dirty" in the one of `windows`, says that something is wrong. A tag reads only those of
  `main`, and no run of a tag saves one.
- The job `tag` comes first, and all others wait for it. For a tag that begins with `v` it runs
  `scripts/check-tag.sh`: `v<version>-test.N` is a test release, `v<version>` a full one, and any
  other tag stops the run before something is built. Its cases are in `scripts/test_check_tag.py`.
- The job `release` runs only for such a tag, after all other jobs. It has the only token that can
  write and runs `scripts/publish-release.sh`, which takes the kind from the tag itself. A test release
  is a pre-release and never the latest one, from any branch. A full release becomes the latest, and
  its commit must be in `main`: merge first, then push the tag. A tag that has a release or was moved
  is refused. `scripts/test_publish_release.py` runs the script with a `gh` that publishes nothing.
- The texts of both are in `scripts/release-notes`. Change the one of a test release with each stage.
