FROM rust:1.101.0-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97

RUN apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates git \
    && rm -rf /var/lib/apt/lists/*

RUN rustup component add clippy rustfmt llvm-tools-preview \
    && cargo install --locked cargo-deny@0.20.2 cargo-llvm-cov@0.9.1 \
    && rm -rf "$CARGO_HOME/registry"

RUN useradd --create-home --uid 1000 --shell /bin/bash dev \
    && mkdir -p "$CARGO_HOME/registry" \
    && chown -R dev:dev "$CARGO_HOME/registry"

USER dev
