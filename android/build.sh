#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
docker build -t mrx-phone android
mkdir -p target
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" -e HOME=/work/target -e CARGO_HOME=/work/target/cargo-home mrx-phone bash android/package.sh "$@"
