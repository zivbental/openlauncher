FROM rust:1.86-slim-bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --release -p openlauncher-index-api

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/openlauncher-index-api /usr/local/bin/openlauncher-index-api
ENV OPENLAUNCHER_INDEX_BIND=0.0.0.0:8080
ENV OPENLAUNCHER_INDEX_DB=/data/index.db
ENV OPENLAUNCHER_WEBSEED_DIR=/data/webseed
EXPOSE 8080
CMD ["openlauncher-index-api"]
