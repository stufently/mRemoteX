#!/bin/bash
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.101.0
out=$PWD/target/apk
mkdir -p "$out"
for arch in aarch64 x86_64; do
    abi=arm64-v8a
    if [[ $arch == x86_64 ]]; then abi=x86_64; fi
    triple=$arch-linux-android
    cc=${triple}28-clang
    export CC_${arch}_linux_android=$cc AR_${arch}_linux_android=llvm-ar
    cargo build --release --locked --target "$triple" -p mrx-android
    mkdir -p "$out/lib/$abi"
    "$cc" -shared -fPIC -O2 -Wl,-z,defs,-z,max-page-size=16384,--exclude-libs,ALL \
        android/bridge.c "target/$triple/release/libmrx_android.a" -ldl -llog -lm \
        -o "$out/lib/$abi/libphone.so"
    llvm-strip "$out/lib/$abi/libphone.so"
done
bash android/apk.sh
