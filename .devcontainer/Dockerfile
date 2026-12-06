FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578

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
