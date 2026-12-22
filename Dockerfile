# Static musl build -> scratch. reqwest is built without TLS (the gateway is
# plain HTTP), so every dependency is pure Rust and the image is the binary.
FROM rust:alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY . .
RUN cargo build --release --locked

FROM scratch
COPY --from=build /src/target/release/inseego-exporter /inseego-exporter
EXPOSE 9858
ENTRYPOINT ["/inseego-exporter"]
