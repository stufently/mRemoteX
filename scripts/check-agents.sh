#!/usr/bin/env bash
# Runs the real agents with our hooks, in Docker and without a network: a server of our own answers
# them, so no model is asked and nothing is paid. By hand, not in the CI: the agents are big, and
# some of them are not free.
#
#   scripts/check-agents.sh [current|oldest] [claude|codex|qwen|antigravity|opencode ...]
#
# "oldest" are the first versions that get hooks, see crates/mrx-agent/src/hook/events.rs.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

versions=${1:-current}
shift || true
case $versions in
current)
    claude=2.1.358 qwen=0.36.0 codex=0.180.0 agy=1.6.7 opencode=2.7.0
    agy_sha256=5b977614001ccb9463753b89073c78ad2a38cb1f28f411512f9f1764e8d7f597
    ;;
oldest)
    claude=2.1.335 qwen=0.26.9 codex=0.165.0 agy=1.5.30 opencode=2.4.0
    agy_sha256=716f4af3c71492cb6b42a71bce39cce7f861c301f6919ba5348c295adb036060
    ;;
*)
    echo "current or oldest?" >&2
    exit 2
    ;;
esac

# The same version as in rust-toolchain.toml.
rust=1.101.0
run="mrx-ag-$$"
image="mrx-ag-agents:$versions"
lab="$PWD/target/agents/$run"
trap 'rm -rf "$lab"' EXIT
mkdir -p "$lab"

docker build --quiet --tag "$image" \
    --build-arg "CLAUDE=$claude" --build-arg "QWEN=$qwen" --build-arg "CODEX=$codex" --build-arg "OPENCODE=$opencode" \
    --build-arg "AGY=$agy" --build-arg "AGY_SHA256=$agy_sha256" tests/agents
docker run --rm --name "$run-hooks" \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/work" --workdir /work \
    --env HOME=/tmp --env CARGO_HOME=/work/target/cargo-home --env CARGO_TARGET_DIR=/work/target/linux-agents \
    --env "RUSTUP_TOOLCHAIN=$rust" \
    "rust:$rust-trixie" cargo run --quiet --locked -p mrx-agent-setup --example hooks >"$lab/hooks.json"
# As the program answers from a notification.
docker run --rm --name "$run-answer" \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/work" --workdir /work \
    --env HOME=/tmp --env CARGO_HOME=/work/target/cargo-home --env CARGO_TARGET_DIR=/work/target/linux-agents \
    --env "RUSTUP_TOOLCHAIN=$rust" --volume "$lab:/lab" \
    "rust:$rust-trixie" sh -c 'cargo build --quiet --locked -p mrx-tmux --example answer &&
        cp target/linux-agents/debug/examples/answer /lab/'
cp tests/agents/{agents.py,answer.py,opencode.py,drive.py,stub.py,tables.py,run.sh,tmux,wrap} crates/mrx-agent/src/hook/agent-status.sh "$lab/"
chmod +x "$lab/run.sh" "$lab/tmux" "$lab/wrap"
echo "agent:x:$(id -u):$(id -g)::/home/agent:/bin/bash" >"$lab/passwd"

docker run --rm --init --name "$run" --network none \
    --user "$(id -u):$(id -g)" \
    --tmpfs "/home/agent:uid=$(id -u),gid=$(id -g),exec" \
    --volume "$lab:/lab:ro" --volume "$lab/passwd:/etc/passwd:ro" \
    --env HOME=/home/agent \
    "$image" /lab/run.sh "$@"
