#!/usr/bin/env bash
# Says what a tag publishes: "vX.Y.Z-test.N" a test release, "vX.Y.Z" a full one. X.Y.Z is the
# version in Cargo.toml of the current folder. Any other tag is an error. The CI asks it
# before the build, and publish-release.sh once more.
set -euo pipefail

fail() {
    echo "::error::$1" >&2
    exit 1
}

[ "$#" -eq 1 ] || fail "usage: $0 TAG"
tag=$1

cargo="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
[[ "$cargo" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "No version found in Cargo.toml."

# In quotes the version is a text: its points are no pattern.
if [[ "$tag" == "v$cargo" ]]; then
    kind="full"
elif [[ "$tag" =~ ^v"$cargo"-test\.[1-9][0-9]*$ ]]; then
    kind="test"
else
    fail "Cargo.toml has version $cargo: the tag must be v$cargo or v$cargo-test.N."
fi

echo "version=${tag#v}"
echo "kind=$kind"
