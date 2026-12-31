#!/usr/bin/env bash
# Runs every check that works on Linux, in Docker, as the current user.
# mrx-app is only checked for formatting: it needs GUI system libraries
# and is built by the Windows CI job.
# The SSH tests talk to the servers of tests/fixture. Everything this script
# starts has a unique name and is removed at the end.
# With --fast the same tests run several programs at a time, see parallel_tests.py. For work on this
# computer: the CI and the last check before a merge run without it.
set -euo pipefail

fast=
case "$#:${1-}" in
0:) ;;
1:--fast) fast=1 ;;
*)
    echo "usage: $0 [--fast]" >&2
    exit 2
    ;;
esac

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# The same version as in rust-toolchain.toml.
rust=1.100.1
run="mrx-fixture-$$"
export MRX_FIXTURE_DIR="$PWD/target/fixture/$run"
compose=(docker compose --project-name "$run" --file tests/fixture/compose.yml)

in_rust() { # docker options -- command
    local options=()
    while [ "$1" != -- ]; do
        options+=("$1")
        shift
    done
    shift
    docker run --rm \
        --user "$(id -u):$(id -g)" \
        --volume "$PWD:/work" \
        --workdir /work \
        --env HOME=/tmp \
        --env CARGO_HOME=/work/target/cargo-home \
        --env CARGO_TARGET_DIR=/work/target/linux \
        "${options[@]}" \
        "rust:$rust-trixie" "$@"
}

random() {
    od -An -N16 -tx1 /dev/urandom | tr -d ' \n'
}

cleanup() {
    # Usually gone by now. A leftover would keep the network alive.
    docker rm --force "$run-keys" "$run-tests" >/dev/null 2>&1 || true
    "${compose[@]}" down --volumes --rmi local --timeout 1 || true
    rm -rf "$MRX_FIXTURE_DIR"
}

# Create it here: Docker or another user must not end up owning it.
mkdir -p target

in_rust --name "mrx-test-linux-$$" -- bash -euc '
    python3 -I -B scripts/test_source_notices.py
    python3 -I -B scripts/test_check_tag.py
    python3 -I -B scripts/test_publish_release.py
    cargo fmt --all --check
    cargo clippy -p mrx-agent -p mrx-agent-setup -p mrx-core -p mrx-import -p mrx-local -p mrx-store -p mrx-term -p mrx-tmux -p mrx-ssh --all-targets --locked -- -D warnings
    cargo test -p mrx-agent -p mrx-agent-setup -p mrx-core -p mrx-import -p mrx-local -p mrx-store -p mrx-term -p mrx-tmux -p mrx-ssh --locked --no-run
'

# Docker gets the secrets by name: values on a command line are visible to all.
MRX_FIXTURE_PASSWORD=$(random)
MRX_FIXTURE_PASSPHRASE=$(random)
# A spare code of pam_google_authenticator has eight digits and does not begin with 0.
MRX_FIXTURE_CODE=$((10000000 + $(od -An -N4 -tu4 /dev/urandom) % 90000000))
export MRX_FIXTURE_PASSWORD MRX_FIXTURE_PASSPHRASE MRX_FIXTURE_CODE

trap cleanup EXIT
mkdir -p "$MRX_FIXTURE_DIR"
# ssh-keygen and ssh refuse to work for a user without a name.
echo "tester:x:$(id -u):$(id -g)::/tmp:/bin/sh" >"$MRX_FIXTURE_DIR/passwd"
"${compose[@]}" build --quiet
docker run --rm \
    --name "$run-keys" \
    --user "$(id -u):$(id -g)" \
    --volume "$MRX_FIXTURE_DIR:/fixture" \
    --volume "$MRX_FIXTURE_DIR/passwd:/etc/passwd:ro" \
    --env HOME=/tmp \
    --env MRX_FIXTURE_PASSPHRASE \
    --entrypoint make-keys.sh \
    "$run-sshd" /fixture
"${compose[@]}" up --detach --wait

tests=(cargo test -p mrx-agent -p mrx-agent-setup -p mrx-core -p mrx-import -p mrx-local -p mrx-store -p mrx-term -p mrx-tmux -p mrx-ssh --locked --offline)
if [ -n "$fast" ]; then
    # Tests in the documentation are no programs of their own.
    tests=(bash -euo pipefail -c '
        "$@" --no-run --message-format=json | python3 -I -B scripts/parallel_tests.py
        "$@" --doc -- --include-ignored
    ' -- "${tests[@]}")
else
    tests+=(-- --include-ignored)
fi

# The network of the fixture has no way out: everything is built by now, and
# rustup must not look for the components of rust-toolchain.toml. Without a name for the user
# in /etc/passwd neither ssh nor a local shell starts.
in_rust \
    --name "$run-tests" \
    --network "${run}_default" \
    --volume "${run}_logs:/logs:ro" \
    --volume "$MRX_FIXTURE_DIR/passwd:/etc/passwd:ro" \
    --env "RUSTUP_TOOLCHAIN=$rust" \
    --env USER=tester \
    --env SHELL=/bin/sh \
    --env MRX_FIXTURE_HOST=sshd \
    --env MRX_FIXTURE_LOGS=/logs \
    --env "MRX_FIXTURE_KEYS=/work/target/fixture/$run" \
    --env MRX_FIXTURE_PASSWORD \
    --env MRX_FIXTURE_PASSPHRASE \
    --env MRX_FIXTURE_CODE \
    -- "${tests[@]}"
