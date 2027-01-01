FROM rust:1.88-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY examples ./examples
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/deckc /usr/local/bin/deckc
WORKDIR /workspace
ENTRYPOINT ["deckc"]
CMD ["mcp", "--root", "/workspace"]
