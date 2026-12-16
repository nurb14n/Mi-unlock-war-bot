# Build dari root repo:
#   docker build -f deploy/docker/Dockerfile -t miwar .

FROM rust:1-slim-bookworm AS builder
WORKDIR /src
ENV CARGO_NET_RETRY=5

# Lapisan dependency: build dengan source tiruan agar cache tidak hilang
# setiap kali kode berubah.
COPY Cargo.toml Cargo.lock ./
COPY crates/micommunity/Cargo.toml crates/micommunity/Cargo.toml
COPY crates/migate/Cargo.toml crates/migate/Cargo.toml
COPY crates/miwar-core/Cargo.toml crates/miwar-core/Cargo.toml
COPY crates/miwar/Cargo.toml crates/miwar/Cargo.toml
RUN mkdir -p crates/micommunity/src crates/migate/src crates/miwar-core/src \
        crates/miwar/src crates/miwar/migrations \
    && echo '' > crates/micommunity/src/lib.rs \
    && echo '' > crates/migate/src/lib.rs \
    && echo '' > crates/miwar-core/src/lib.rs \
    && echo '' > crates/miwar/src/lib.rs \
    && echo 'fn main() {}' > crates/miwar/src/main.rs \
    && cargo build --release -p miwar

COPY crates ./crates
RUN touch crates/*/src/lib.rs crates/miwar/src/main.rs \
    && cargo build --release -p miwar

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /var/lib/miwar --shell /usr/sbin/nologin miwar \
    && mkdir -p /var/lib/miwar /etc/miwar \
    && chown -R miwar:miwar /var/lib/miwar

COPY --from=builder /src/target/release/miwar /usr/local/bin/miwar

USER miwar
WORKDIR /var/lib/miwar
EXPOSE 8081
ENTRYPOINT ["/usr/local/bin/miwar"]
