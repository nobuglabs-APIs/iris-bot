# syntax=docker/dockerfile:1.7
FROM rust:1.100.1-bookworm AS builder

ARG PACKAGE
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY services ./services
COPY src ./src
COPY migrations ./migrations
COPY static ./static

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release -p "${PACKAGE}" \
    && cp "target/release/${PACKAGE}" /usr/local/bin/service

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home --shell /usr/sbin/nologin iris

COPY --from=builder /usr/local/bin/service /usr/local/bin/service

USER 10001:10001
EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/service"]
