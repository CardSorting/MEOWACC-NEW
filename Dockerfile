# [LAYER: INFRASTRUCTURE]
# syntax=docker/dockerfile:1.7

FROM --platform=$BUILDPLATFORM node:22-bookworm-slim AS frontend-builder

WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN --mount=type=cache,id=meowacc-npm-cache,target=/root/.npm \
    npm ci --prefer-offline --no-audit
COPY frontend/ ./
RUN npm run build

FROM --platform=$BUILDPLATFORM rust:1.88-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN --mount=type=cache,id=meowacc-cargo-reg,target=/usr/local/cargo/registry \
    --mount=type=cache,id=meowacc-cargo-target,target=/app/target \
    cargo build --release --bin meowacc && \
    mkdir -p /out && \
    cp target/release/meowacc /out/meowacc && \
    chmod 0755 /out/meowacc

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /var/lib/meowacc meowacc

WORKDIR /var/lib/meowacc
COPY --from=builder /out/meowacc /usr/local/bin/meowacc
COPY --from=frontend-builder /app/frontend/out /var/lib/meowacc/frontend/out

ENV MEOWACC_BIND=0.0.0.0:8080
ENV MEOWACC_DATA_DIR=/var/lib/meowacc/data
ENV MEOWACC_UI_DIST_DIR=/var/lib/meowacc/frontend/out

RUN mkdir -p /var/lib/meowacc/data && chown -R meowacc:meowacc /var/lib/meowacc
USER meowacc

EXPOSE 8080
VOLUME ["/var/lib/meowacc/data"]

CMD ["meowacc", "serve"]
