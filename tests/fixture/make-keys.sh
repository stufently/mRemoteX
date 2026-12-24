#!/usr/bin/env bash
# Makes the throwaway client keys for the SSH tests in the directory $1.
# MRX_FIXTURE_PASSPHRASE protects the keys with "phrase" in the name.
set -euo pipefail
umask 077

cd "$1"
mkdir -m 755 public

openssh() { # name, type, passphrase
    ssh-keygen -q -t "$2" -N "$3" -C "$1" -f "$1"
    mv "$1.pub" public/
}

ppk() { # name, type, format version, file with the passphrase
    puttygen -q -t "$2" --ppk-param "version=$3" -C "$1" --new-passphrase "$4" -o "$1"
    puttygen -L "$1" -o "public/$1.pub"
}

openssh ed25519 ed25519 ''
openssh rsa rsa ''
openssh ecdsa ecdsa ''
openssh ed25519-phrase ed25519 "$MRX_FIXTURE_PASSPHRASE"

phrase=$(mktemp)
empty=$(mktemp)
trap 'rm -f "$phrase" "$empty"' EXIT
printf '%s\n' "$MRX_FIXTURE_PASSPHRASE" >"$phrase"

ppk v2.ppk rsa 2 "$empty"
ppk v2-phrase.ppk rsa 2 "$phrase"
ppk v3.ppk ed25519 3 "$empty"
ppk v3-phrase.ppk ed25519 3 "$phrase"

chmod 644 public/*.pub
