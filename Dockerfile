FROM rustlang/rust:nightly as builder

WORKDIR /app

COPY . .

RUN cargo fetch

COPY cluster_init.sh /app/cluster_init.sh
RUN chmod +x /app/cluster_init.sh

CMD ["./cluster_init.sh"]
