# syntax=docker/dockerfile:1.7

# =============================================================================
# Stage 1: Chef base (prebuilt cargo-chef + musl-tools for static linking)
# =============================================================================
FROM lukemathwalker/cargo-chef:latest-rust-1-slim-bookworm AS chef
ARG TARGETARCH
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends musl-tools \
    && rm -rf /var/lib/apt/lists/* \
    && case "${TARGETARCH:-amd64}" in \
         amd64) echo "x86_64-unknown-linux-musl" > /tmp/rust_target ;; \
         arm64) echo "aarch64-unknown-linux-musl" > /tmp/rust_target ;; \
         *) echo "Unsupported TARGETARCH: ${TARGETARCH}" >&2; exit 1 ;; \
       esac \
    && rustup target add "$(cat /tmp/rust_target)"

# =============================================================================
# Stage 2: Planner (isolates Cargo dependency graph into recipe.json)
# =============================================================================
FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

# =============================================================================
# Stage 3: Builder (caches cooked deps + BuildKit registry/git/target mounts)
# =============================================================================
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json

RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=cargo-target-${TARGETARCH},target=/app/target,sharing=locked \
    RUST_TARGET="$(cat /tmp/rust_target)" \
    && RUSTFLAGS="-C target-feature=+crt-static" \
       cargo chef cook --release --target "$RUST_TARGET" --recipe-path recipe.json

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=cargo-target-${TARGETARCH},target=/app/target,sharing=locked \
    RUST_TARGET="$(cat /tmp/rust_target)" \
    && RUSTFLAGS="-C target-feature=+crt-static" \
       cargo build --release --locked --target "$RUST_TARGET" -p aevum-web -p aevum-cli \
    && install -m 0555 "target/${RUST_TARGET}/release/aevum-web" /app/aevum-web \
    && install -m 0555 "target/${RUST_TARGET}/release/aevum-cli" /app/aevum-cli

# =============================================================================
# Stage 4: Distroless Static Non-Root Runtime (~12-15 MB, zero shell/curl/apt)
# =============================================================================
FROM gcr.io/distroless/static-debian12:nonroot AS runtime

LABEL org.opencontainers.image.title="AevumCoP" \
      org.opencontainers.image.description="Hardware-adaptive Confirmation of Payee, Guarded Escrow & Streaming Payroll on QDay Aevum Testnet (Chain ID 44005, tUSD8)" \
      org.opencontainers.image.licenses="Apache-2.0" \
      org.opencontainers.image.source="https://github.com/Seintian/qday-aevum"

WORKDIR /srv/aevum
COPY --from=builder --chown=nonroot:nonroot /app/aevum-web /usr/local/bin/aevum-web
COPY --from=builder --chown=nonroot:nonroot /app/aevum-cli /usr/local/bin/aevum-cli
COPY --chown=nonroot:nonroot web ./web

USER nonroot:nonroot
ENV BIND_ADDR=0.0.0.0:8080 \
    WEB_DIR=/srv/aevum/web \
    HEALTHCHECK_PORT=8080
EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=3s --start-period=3s --retries=3 \
  CMD ["/usr/local/bin/aevum-web", "--healthcheck"]

ENTRYPOINT ["/usr/local/bin/aevum-web"]
