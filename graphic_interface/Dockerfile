FROM rustlang/rust:nightly AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin graphic_interface

ENTRYPOINT ["./target/release/graphic_interface"]
