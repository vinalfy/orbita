# Orbita server image (Axum + SQLite). Tidak ada secret di image; isi lewat env hosting.

FROM rust:bookworm AS builder
WORKDIR /build
ENV CARGO_TARGET_DIR=/build/target
COPY server/Cargo.toml server/Cargo.lock ./server/
COPY server/src ./server/src
RUN cargo build --release --manifest-path server/Cargo.toml --bin starlord-server

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 orbita \
    && useradd --system --uid 10001 --gid orbita --home-dir /data --shell /usr/sbin/nologin orbita \
    && mkdir -p /data \
    && chown orbita:orbita /data

COPY --from=builder /build/target/release/starlord-server /usr/local/bin/orbita-server

ENV ORBITA_DB=/data/orbita.db
WORKDIR /data
USER orbita
EXPOSE 8787
VOLUME /data

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${PORT:-8787}/api/health" || exit 1

ENTRYPOINT ["orbita-server"]
