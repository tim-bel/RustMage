# syntax=docker/dockerfile:1

# =============================================================================
# Stage 1: Build the React / TypeScript frontend (client/dist/)
# =============================================================================
FROM node:22-alpine AS frontend-builder

WORKDIR /app/client

COPY client/package.json client/package-lock.json ./
RUN npm ci

COPY client/ ./
RUN npm run build

# =============================================================================
# Stage 2: Build the Rust mage-server binary with dependency layer caching
# =============================================================================
FROM rust:1-bookworm AS backend-builder

WORKDIR /app

# Copy workspace manifests first so third-party crate compilation is cached
COPY Cargo.toml Cargo.lock ./
COPY crates/mage-core/Cargo.toml crates/mage-core/Cargo.toml
COPY crates/mage-dsl/Cargo.toml crates/mage-dsl/Cargo.toml
COPY crates/mage-protocol/Cargo.toml crates/mage-protocol/Cargo.toml
COPY crates/mage-server/Cargo.toml crates/mage-server/Cargo.toml
COPY crates/mage-ai/Cargo.toml crates/mage-ai/Cargo.toml
COPY crates/mage-migrator/Cargo.toml crates/mage-migrator/Cargo.toml

# Pre-build workspace dependencies using minimal stub source files
RUN mkdir -p \
      crates/mage-core/src \
      crates/mage-dsl/src \
      crates/mage-protocol/src \
      crates/mage-server/src \
      crates/mage-ai/src \
      crates/mage-migrator/src \
    && touch \
      crates/mage-core/src/lib.rs \
      crates/mage-dsl/src/lib.rs \
      crates/mage-protocol/src/lib.rs \
      crates/mage-server/src/lib.rs \
      crates/mage-ai/src/lib.rs \
      crates/mage-migrator/src/lib.rs \
    && printf 'fn main() {}\n' > crates/mage-server/src/main.rs \
    && printf 'fn main() {}\n' > crates/mage-migrator/src/main.rs \
    && cargo build --release --locked -p mage-server \
    && rm -rf \
      crates/mage-core/src \
      crates/mage-dsl/src \
      crates/mage-protocol/src \
      crates/mage-server/src \
      crates/mage-ai/src \
      crates/mage-migrator/src \
      target/release/.fingerprint/mage-* \
      target/release/deps/libmage_* \
      target/release/deps/mage_server* \
      target/release/mage-server

# Copy real crate sources and compile the release binary
COPY crates ./crates
RUN cargo build --release --locked -p mage-server \
    && strip /app/target/release/mage-server

# =============================================================================
# Stage 3: Minimal Debian Bookworm runtime image (non-root, single port 2060)
# =============================================================================
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 1000 xmage \
    && useradd --uid 1000 --gid xmage --no-create-home --home-dir /app --shell /usr/sbin/nologin xmage

WORKDIR /app

COPY --from=backend-builder --chown=xmage:xmage /app/target/release/mage-server /app/mage-server
COPY --from=frontend-builder --chown=xmage:xmage /app/client/dist /app/client/dist
COPY --chown=xmage:xmage data/sets /app/data/sets

RUN mkdir -p /app/data/images \
    && chown -R xmage:xmage /app

ENV MAGE_BIND=0.0.0.0 \
    MAGE_PORT=2060 \
    MAGE_DATA_DIR=/app/data/sets \
    MAGE_IMAGE_CACHE_DIR=/app/data/images \
    MAGE_STATIC_DIR=/app/client/dist \
    RUST_LOG=mage_server=info,tower_http=info

VOLUME ["/app/data/images"]

USER xmage

EXPOSE 2060

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD ["sh", "-c", "curl -fsS -o /dev/null http://localhost:${MAGE_PORT:-2060}/api/health"]

CMD ["/app/mage-server"]
