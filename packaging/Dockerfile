# Build environment for packaging/build.sh (used by CI when Docker is available).
FROM debian:12
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git build-essential python3 rpm squashfs-tools zstd xz-utils file \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && rustup component add rustfmt clippy \
    && rustup target add x86_64-unknown-linux-musl
WORKDIR /src
