FROM rustlang/rust:nightly AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin microservice

ENTRYPOINT ["./target/release/microservice"]
