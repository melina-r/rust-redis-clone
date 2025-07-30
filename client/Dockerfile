FROM rustlang/rust:nightly AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin client

COPY scripts/client_commands.txt /app/client_commands.txt
COPY scripts/auto_client.sh /app/auto_client.sh
RUN chmod +x /app/auto_client.sh

CMD ["/app/auto_client.sh"]
