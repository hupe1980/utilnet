# CI sets this for every job.
export RUSTFLAGS := "-D warnings"

default: ci

# Everything CI gates on, runnable locally.
ci: test lint wasm deny msrv package site-build

test:
    cargo test --all-features
    cargo test
    cargo run --release --example street -- 2000
    cargo run --example check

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

# The documentation site, served with live reload.
site:
    zola --root site serve

# The site built with its internal links checked, as CI and the Pages workflow build it.
site-build:
    zola --root site build
