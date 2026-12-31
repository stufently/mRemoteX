#!/usr/bin/env bash
# Makes the icon of the program (mremotex.ico) and the picture of its notifications (mremotex.png)
# out of the drawings next to them. Needs only Docker. By hand, after a change of a drawing:
# the results are in git, and no build runs this.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../crates/mrx-app/windows"

docker run --rm \
    --user "$(id -u):$(id -g)" \
    --network none \
    --volume "$PWD:/work" \
    --workdir /work \
    --env HOME=/tmp \
    --entrypoint bash \
    dpokidov/imagemagick:7.1.2-12@sha256:87998ec1b8127b2f73f626f74f7b05e8827f9d7605fa52da5370588f7e53cee1 \
    -euc '
        # Much larger first: that gives smooth edges.
        draw() { # drawing, its own size, size of the picture, how many times larger
            magick -background none -density "$((96 * $4 * $3 / $2))" "$1" \
                -filter Box -resize "$3x$3" -strip "PNG32:/tmp/$3.png"
        }
        for size in 16 20 24; do draw "mremotex-$size.svg" "$size" "$size" 64; done
        for size in 32 40 48 64; do draw mremotex.svg 64 "$size" 64; done
        draw mremotex.svg 64 256 16
        cd /tmp
        magick 16.png 20.png 24.png 32.png 40.png 48.png 64.png 256.png /work/mremotex.ico
        cp 256.png /work/mremotex.png
    '
