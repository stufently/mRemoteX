#!/usr/bin/env bash
# Runs every check that works on Linux, in Docker, as the current user. Without an argument all
# parts at the same time, each with a folder of its own in target/. The CI has a job for each:
#   lint     the tests of the scripts, the formatting of the whole workspace, clippy
#   agents   the tests of mrx-agent and mrx-tmux, and of mrx-core and mrx-term, which need no server
#   setup    the tests of mrx-agent-setup
#   crates   the tests of all others but mrx-app
#   window   the tests of mrx-app. What only Windows has is for the CI.
# The tests of "agents", "setup" and "crates" talk to the servers of tests/fixture. Each part has its own
# ones: the tests see the processes and the files of each other there. Everything this script
# starts has a unique name and is removed at the end.
set -euo pipefail

parts=(lint agents setup crates window)
agents=(-p mrx-agent -p mrx-core -p mrx-term -p mrx-tmux)
setup=(-p mrx-agent-setup)
crates=(-p mrx-import -p mrx-local -p mrx-ssh -p mrx-store)

cd "$(dirname "${BASH_SOURCE[0]}")/.."
# The crates that cargo downloads. The CI has them outside of the workspace, because its cache takes
# every crate inside for one of the workspace, and throws it away.
export MRX_CARGO_HOME="${MRX_CARGO_HOME:-$PWD/target/cargo-home}"
# Create it here: Docker or another user must not end up owning it.
mkdir -p target "$MRX_CARGO_HOME"

if [ $# = 0 ]; then
    for part in "${parts[@]}"; do
        scripts/test-linux.sh "$part" >"target/$part.log" 2>&1 &
        running+=($!)
    done
    # Ctrl+C reaches the parts, too, and they clean up.
    trap 'wait' INT TERM
    failed=()
    for i in "${!parts[@]}"; do
        part=${parts[i]}
        if wait "${running[i]}"; then
            echo "ok      $part"
        else
            failed+=("$part")
            tail -n 60 "target/$part.log"
            echo "FAILED  $part, all of it is in target/$part.log"
        fi
    done
    echo "$SECONDS s"
    [ ${#failed[@]} = 0 ]
    exit
fi

part=$1
if [ $# != 1 ] || [[ " ${parts[*]} " != *" $part "* ]]; then
    echo "usage: $0 [${parts[*]}]" >&2
    exit 2
fi

# The same version as in rust-toolchain.toml.
rust=1.101.0
image="rust:$rust-trixie"
run="mrx-$part-$$"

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
        --volume "$MRX_CARGO_HOME:/cargo-home" \
        --workdir /work \
        --env HOME=/tmp \
        --env CARGO_HOME=/cargo-home \
        --env "CARGO_TARGET_DIR=/work/target/linux-$part" \
        --env CARGO_INCREMENTAL=0 \
        --env CARGO_PROFILE_DEV_DEBUG=0 \
        --env CARGO_TERM_COLOR=never \
        "${options[@]}" \
        "$image" "$@"
}

random() {
    od -An -N16 -tx1 /dev/urandom | tr -d ' \n'
}

if [ "$part" = lint ]; then
    in_rust --name "$run" -- bash -euc '
        python3 -I -B scripts/test_source_notices.py
        python3 -I -B scripts/test_check_tag.py
        python3 -I -B scripts/test_publish_release.py
        python3 -I -B scripts/test_parallel_tests.py
        cargo fmt --all --check
        cargo clippy "$@" --all-targets --locked -- -D warnings
    ' -- "${agents[@]}" "${setup[@]}" "${crates[@]}"
    exit
fi

# Neither ssh nor a local shell works for a user without a name.
passwd() {
    echo "tester:x:$(id -u):$(id -g)::/tmp:/bin/sh"
}
as_user=(--env USER=tester --env SHELL=/bin/sh)

if [ "$part" = window ]; then
    image=mrx-window-tests
    docker build --quiet --build-arg "RUST=$rust" --tag "$image" tests/window
    mkdir -p "target/linux-$part"
    passwd >"target/linux-$part/passwd"
    # More windows at the same time only get in the way of each other.
    threads=$(nproc)
    in_rust \
        --name "$run" \
        --volume "$PWD/target/linux-$part/passwd:/etc/passwd:ro" \
        "${as_user[@]}" \
        -- cargo test -p mrx-app --locked -- --test-threads "$((threads < 12 ? threads : 12))"
    exit
fi

export MRX_FIXTURE_DIR="$PWD/target/fixture/$run"
compose=(docker compose --project-name "$run" --file tests/fixture/compose.yml)

cleanup() {
    wait
    # Usually gone by now. A leftover would keep the network alive.
    docker rm --force "$run-build" "$run-keys" "$run-tests" >/dev/null 2>&1 || true
    "${compose[@]}" down --volumes --rmi local --timeout 1 || true
    rm -rf "$MRX_FIXTURE_DIR"
}

# Docker gets the secrets by name: values on a command line are visible to all.
MRX_FIXTURE_PASSWORD=$(random)
MRX_FIXTURE_PASSPHRASE=$(random)
# A spare code of pam_google_authenticator has eight digits and does not begin with 0.
MRX_FIXTURE_CODE=$((10000000 + $(od -An -N4 -tu4 /dev/urandom) % 90000000))
export MRX_FIXTURE_PASSWORD MRX_FIXTURE_PASSPHRASE MRX_FIXTURE_CODE

# Only the tests of tmux need all servers, see tests/fixture/compose.yml.
services=(sshd)
if [ "$part" = agents ]; then
    services=()
fi

start_servers() {
    passwd >"$MRX_FIXTURE_DIR/passwd"
    "${compose[@]}" build --quiet "${services[@]}"
    docker run --rm \
        --name "$run-keys" \
        --user "$(id -u):$(id -g)" \
        --volume "$MRX_FIXTURE_DIR:/fixture" \
        --volume "$MRX_FIXTURE_DIR/passwd:/etc/passwd:ro" \
        --env HOME=/tmp \
        --env MRX_FIXTURE_PASSPHRASE \
        --entrypoint make-keys.sh \
        "$run-sshd" /fixture
    "${compose[@]}" up --detach --wait "${services[@]}"
}

trap cleanup EXIT
mkdir -p "$MRX_FIXTURE_DIR" "target/linux-$part"
# The servers are ready when the tests are built.
(set -e; start_servers) &
servers=$!

# In the folder of this run: the same part can run twice at a time.
programs="PROGRAMS=/work/target/fixture/$run/programs.json"
declare -n packages=$part
tests=(cargo test "${packages[@]}" --locked)
in_rust --name "$run-build" --env "$programs" -- bash -euc '
    "$@" --no-run --message-format=json >"$PROGRAMS"
' -- "${tests[@]}"
wait "$servers"

# The network of the fixture has no way out: everything is built by now, and
# rustup must not look for the components of rust-toolchain.toml.
in_rust \
    --name "$run-tests" \
    --env "$programs" \
    --network "${run}_default" \
    --volume "${run}_logs:/logs:ro" \
    --volume "$MRX_FIXTURE_DIR/passwd:/etc/passwd:ro" \
    --env "RUSTUP_TOOLCHAIN=$rust" \
    "${as_user[@]}" \
    --env MRX_FIXTURE_HOST=sshd \
    --env MRX_FIXTURE_LOGS=/logs \
    --env "MRX_FIXTURE_KEYS=/work/target/fixture/$run" \
    --env MRX_FIXTURE_PASSWORD \
    --env MRX_FIXTURE_PASSPHRASE \
    --env MRX_FIXTURE_CODE \
    -- bash -euc '
        python3 -I -B scripts/parallel_tests.py <"$PROGRAMS"
        # Tests in the documentation are no programs of their own.
        "$@" --doc -- --include-ignored
    ' -- "${tests[@]}" --offline
