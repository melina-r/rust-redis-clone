#!/bin/bash
set -e

SERVER_PATH="/app/server"
CLIENT_PATH="/app/client"

echo "Iniciando nodos del cluster Redis..."

# Grupo A
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/redisA.config" &
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/replA1.config" replicaof=127.0.0.1:17379 &
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/replA2.config" replicaof=127.0.0.1:17379 &

# Grupo B
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/redisB.config" &
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/replB1.config" replicaof=127.0.0.1:17389 &
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/replB2.config" replicaof=127.0.0.1:17389 &

# Grupo C
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/redisC.config" &
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/replC1.config" replicaof=127.0.0.1:17399 &
cargo run --manifest-path "$SERVER_PATH/Cargo.toml" -- "$SERVER_PATH/src/save_files/replC2.config" replicaof=127.0.0.1:17399 &

sleep 60

echo "Inicializando cluster en un solo cliente..."
cargo run --manifest-path "$CLIENT_PATH/Cargo.toml" -- <<EOF
127.0.0.1:6379
meet 127.0.0.1 16389
meet 127.0.0.1 16399
exit
EOF

sleep 30

cargo run --manifest-path "$CLIENT_PATH/Cargo.toml" -- <<EOF
127.0.0.1:6379
neighbors
exit
EOF

wait