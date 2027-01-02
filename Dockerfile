# [LAYER: INFRASTRUCTURE]
# syntax=docker/dockerfile:1.7

FROM --platform=$BUILDPLATFORM node:22-bookworm-slim AS frontend-builder

WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN --mount=type=cache,id=meowacc-npm-cache,target=/root/.npm \
    npm ci --prefer-offline --no-audit
COPY bin/meow-arena.mjs /app/bin/meow-arena.mjs
COPY frontend/ ./
RUN npm run build

FROM --platform=$BUILDPLATFORM rust:1.88-bookworm AS builder

ARG BUILDARCH
ARG TARGETARCH

# Cross-compile natively on BUILDPLATFORM when BUILDARCH != TARGETARCH (e.g. arm64 host -> linux/amd64 Cloudflare Container).
RUN set -eu; \
    { \
      echo "CARGO_TARGET_FLAG=''"; \
      echo "CARGO_OUT_BIN='target/release/meowacc'"; \
    } > /etc/meowacc-build.env; \
    if [ "${BUILDARCH}" != "${TARGETARCH}" ]; then \
      case "${TARGETARCH}" in \
        amd64) \
          apt-get update && apt-get install -y --no-install-recommends gcc-x86-64-linux-gnu libc6-dev-amd64-cross \
          && rm -rf /var/lib/apt/lists/* \
          && rustup target add x86_64-unknown-linux-gnu; \
          { \
            echo "CARGO_TARGET_FLAG='--target x86_64-unknown-linux-gnu'"; \
            echo "CARGO_OUT_BIN='target/x86_64-unknown-linux-gnu/release/meowacc'"; \
            echo "export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc"; \
            echo "export CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc"; \
          } > /etc/meowacc-build.env ;; \
        arm64) \
          apt-get update && apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu libc6-dev-arm64-cross \
          && rm -rf /var/lib/apt/lists/* \
          && rustup target add aarch64-unknown-linux-gnu; \
          { \
            echo "CARGO_TARGET_FLAG='--target aarch64-unknown-linux-gnu'"; \
            echo "CARGO_OUT_BIN='target/aarch64-unknown-linux-gnu/release/meowacc'"; \
            echo "export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc"; \
            echo "export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc"; \
          } > /etc/meowacc-build.env ;; \
        *) echo "Unsupported cross-target architecture: ${TARGETARCH}" >&2; exit 1 ;; \
      esac; \
    fi

WORKDIR /app

# Step 1: Copy manifests & lockfile so dependency builds stay cached across src edits.
COPY Cargo.toml Cargo.lock* ./

# Step 2: Pre-compile third-party crates with stub entrypoint.
RUN --mount=type=cache,id=meowacc-cargo-reg-${TARGETARCH},target=/usr/local/cargo/registry \
    --mount=type=cache,id=meowacc-cargo-git-${TARGETARCH},target=/usr/local/cargo/git \
    --mount=type=cache,id=meowacc-cargo-target-${BUILDARCH}-${TARGETARCH},target=/app/target \
    set -eu; \
    . /etc/meowacc-build.env; \
    mkdir -p src; \
    printf 'pub fn _stub() {}\n' > src/lib.rs; \
    printf 'fn main() {}\n' > src/main.rs; \
    cargo build --release --bin meowacc ${CARGO_TARGET_FLAG}; \
    rm -rf src \
      target/release/meowacc target/release/deps/meowacc* target/release/deps/libmeowacc* \
      target/*/release/meowacc target/*/release/deps/meowacc* target/*/release/deps/libmeowacc*

# Step 3: Copy application sources and compile final release binary.
COPY src ./src
RUN --mount=type=cache,id=meowacc-cargo-reg-${TARGETARCH},target=/usr/local/cargo/registry \
    --mount=type=cache,id=meowacc-cargo-git-${TARGETARCH},target=/usr/local/cargo/git \
    --mount=type=cache,id=meowacc-cargo-target-${BUILDARCH}-${TARGETARCH},target=/app/target \
    set -eu; \
    . /etc/meowacc-build.env; \
    cargo build --release --bin meowacc ${CARGO_TARGET_FLAG}; \
    mkdir -p /out; \
    cp "${CARGO_OUT_BIN}" /out/meowacc; \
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

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/meowacc", "serve"]
