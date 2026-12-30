FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo test --locked --release && cargo build --locked --release

FROM debian:bookworm-slim
COPY --from=build /app/target/release/rust-rag-assistant /usr/local/bin/folio
USER 10001:10001
ENTRYPOINT ["folio"]
CMD ["serve"]
