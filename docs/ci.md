# CI and licenses

Read this before you change the CI, the packaging, a dependency or the license lists.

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
