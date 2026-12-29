FROM rust:1-bookworm AS builder

# diesel's postgres feature links against libpq.
RUN apt-get update \
    && apt-get install -y --no-install-recommends libpq-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Build first with only the manifest so dependency layers stay cached
# while source-only changes are made.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo 'fn main() {}' > src/main.rs \
    && echo '' > src/lib.rs \
    && cargo build --release --locked || true
RUN rm -rf src

COPY migrations ./migrations
COPY src ./src
RUN touch src/main.rs src/lib.rs \
    && cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 appuser

WORKDIR /app
COPY --from=builder /app/target/release/byjens_shop /app/byjens_shop

# Production by default inside the image: fail-closed admin auth
# (ADMIN_API_KEY must be supplied at runtime) and bind all interfaces
# so Docker port publishing can reach the server. The local
# development default (127.0.0.1:3000) is unchanged outside Docker.
ENV APP_ENV=production \
    SERVER_ADDRESS=0.0.0.0:3000

USER appuser
EXPOSE 3000

# Readiness (database-backed), not bare liveness: the container is
# only healthy when the application can serve database-dependent
# requests. GET /health remains the unauthenticated liveness probe.
HEALTHCHECK --interval=30s --timeout=3s --retries=3 \
    CMD curl -fs http://127.0.0.1:3000/ready || exit 1

CMD ["/app/byjens_shop"]
