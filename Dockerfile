# Dockerfile
FROM rustlang/rust:nightly as builder

WORKDIR /app

# Copiar el proyecto completo
COPY . .

# Compilar todos los binarios en release
RUN cargo build --release

# Runtime
FROM debian:bookworm-slim

# Instalar dependencias mínimas si las hay (como libssl, si usás TLS)
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

# Copiar los binarios desde la etapa de compilación
COPY --from=builder /app/target/release/server /usr/local/bin/server
COPY --from=builder /app/target/release/client /usr/local/bin/client
COPY --from=builder /app/target/release/cluster_init /usr/local/bin/cluster_init

# Copiar archivos de configuración
COPY server/src/save_files /config

WORKDIR /config
