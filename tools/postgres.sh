#!/usr/bin/env bash
# Run only against our own throwaway instance. Never read a developer's database URL.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target/postgres"
manifest=tools/postgres/Cargo.toml
cargo fmt --manifest-path "$manifest" -- --check
cargo clippy --locked --manifest-path "$manifest" -- -D warnings
cargo build --locked --manifest-path "$manifest"
POSTGRES_PASSWORD=$(openssl rand -hex 24)
export POSTGRES_PASSWORD
id=$(docker run --rm -d -p 127.0.0.1::5432 -e POSTGRES_PASSWORD postgres:17)
trap 'docker rm -f "$id" >/dev/null' EXIT
port=$(docker port "$id" 5432/tcp | cut -d: -f2)
for _ in {1..45}; do
    if docker exec "$id" pg_isready -h 127.0.0.1 -U postgres >/dev/null; then
        UTILNET_PG_PORT="$port" UTILNET_PG_PASSWORD="$POSTGRES_PASSWORD" "$CARGO_TARGET_DIR/debug/utilnet-postgres-check"
        exit 0
    fi
    sleep 1
done
echo "PostgreSQL failed to start" >&2
exit 1
