# CI sets this for every job.
export RUSTFLAGS := "-D warnings"

default: ci

# Everything CI gates on, runnable locally.
ci: test lint wasm deny msrv package

test:
    cargo test --all-features
    cargo test
    cargo run --release --example street -- 2000

lint:
    cargo fmt --all -- --check
    cargo clippy --all-targets --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features

wasm:
    cargo build --lib --target wasm32-unknown-unknown --all-features

deny:
    cargo deny check

msrv:
    cargo +1.85 build --lib --all-features

package:
    cargo package --allow-dirty
