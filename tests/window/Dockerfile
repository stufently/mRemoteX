# What the window of mrx-app needs on Linux. The program itself is only for Windows: this is for its
# tests, see scripts/test-linux.sh.
ARG RUST
FROM rust:${RUST}-trixie

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        clang cmake fonts-cascadia-code fonts-dejavu-core libfontconfig-dev libfreetype-dev \
        libwayland-dev libx11-xcb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*
