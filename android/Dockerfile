FROM rust:1.101.0-trixie
RUN apt-get update && apt-get install -y --no-install-recommends default-jdk-headless zip && rm -rf /var/lib/apt/lists/*
RUN rustup target add aarch64-linux-android x86_64-linux-android
WORKDIR /sdk
RUN set -eu; for item in \
    d52b3062af96f7c4dfdca5a479cd1db33ae83762:platform-37.2_r02.zip \
    70954e99f4c3d9d46ee70fa32624672fe7cd6ebe:build-tools_r37_linux.zip \
    5107f898313790e449e87eee2183d9a20602dee9:android-ndk-r30-linux.zip; do \
    curl -fsSL --retry 3 "https://dl.google.com/android/repository/${item#*:}" -o sdk.zip; \
    echo "${item%:*}  sdk.zip" | sha1sum -c -; unzip -q sdk.zip; rm sdk.zip; done
ENV PATH="/sdk/android-ndk-r30/toolchains/llvm/prebuilt/linux-x86_64/bin:${PATH}"
WORKDIR /work
