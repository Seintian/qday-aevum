# syntax=docker/dockerfile:1

FROM rust:1-slim-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates

RUN cargo build --release -p aevum-web -p aevum-cli

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home aevum

WORKDIR /srv/aevum
COPY --from=builder /app/target/release/aevum-web /usr/local/bin/aevum-web
COPY --from=builder /app/target/release/aevum-cli /usr/local/bin/aevum-cli
COPY web ./web

USER aevum
ENV BIND_ADDR=0.0.0.0:8080
ENV WEB_DIR=/srv/aevum/web
EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=3s --start-period=5s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1

ENTRYPOINT ["/usr/local/bin/aevum-web"]
