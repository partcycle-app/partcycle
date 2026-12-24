# syntax=docker/dockerfile:1

# Keep in step with rust-toolchain.toml.
FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --bin api \
    && cp target/release/api /api

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 app \
    && mkdir -p /var/lib/partcycle/spool \
    && chown app /var/lib/partcycle/spool
COPY --from=build /api /usr/local/bin/api
USER app
ENV LISTEN_ADDR=0.0.0.0:8080 \
    SPOOL_DIR=/var/lib/partcycle/spool
EXPOSE 8080
CMD ["api"]
