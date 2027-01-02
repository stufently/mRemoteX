#!/bin/bash
# Include license texts from the exact crates used for the two native libraries.
set -euo pipefail
shopt -s nullglob nocaseglob
for triple in aarch64-linux-android x86_64-linux-android; do
    cargo tree --locked -p mrx-android --target "$triple" --edges normal --prefix none --format '{p}'
done | sort -u >target/apk/deps
while read -r name version path; do
    [[ -z "$path" ]] || continue
    package="$name-${version#v}"
    dirs=("$CARGO_HOME"/registry/src/*/"$package")
    files=("${dirs[0]}"/{license*,copying*,notice*,copyright*} licenses/"$package".* "${dirs[0]}"/aws-lc/LICENSE)
    printf '\n%s\n' "$package"
    found=false
    for file in "${files[@]}"; do
        if [[ -f "$file" ]]; then
            cat "$file"; printf '\n'
            found=true
        fi
    done
    if ! "$found"; then
        grep -qx 'license = "Apache-2.0"' "${dirs[0]}/Cargo.toml" || { echo "Missing license for $package" >&2; exit 1; }
        cat /usr/share/common-licenses/Apache-2.0
    fi
done <target/apk/deps
