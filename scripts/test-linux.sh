#!/usr/bin/env bash
# Runs every check that works on Linux, in Docker, as the current user.
# mrx-app is only checked for formatting: it needs GUI system libraries
# and is built by the Windows CI job.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
# Create it here: Docker or another user must not end up owning it.
mkdir -p target

docker run --rm \
    --name "mrx-test-linux-$$" \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/work" \
    --workdir /work \
    --env HOME=/tmp \
    --env CARGO_HOME=/work/target/cargo-home \
    --env CARGO_TARGET_DIR=/work/target/linux \
    rust:1.100.1-trixie \
    bash -euc '
        cargo fmt --all --check
        cargo clippy -p mrx-term -p mrx-ssh --all-targets --locked -- -D warnings
        cargo test -p mrx-term -p mrx-ssh --locked
    '
