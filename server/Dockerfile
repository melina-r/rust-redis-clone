FROM rustlang/rust:nightly

WORKDIR /app
COPY . .

RUN cargo build --release --bin server

ENTRYPOINT ["./target/release/server"]
