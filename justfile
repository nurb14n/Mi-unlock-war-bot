# Urutan verifikasi wajib sebelum commit.
check:
    cargo fmt --manifest-path backend/Cargo.toml --all --check
    cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings
    cargo test --manifest-path backend/Cargo.toml --workspace

fmt:
    cargo fmt --manifest-path backend/Cargo.toml --all

lint:
    cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings

test:
    cargo test --manifest-path backend/Cargo.toml --workspace

run:
    cargo run --manifest-path backend/Cargo.toml -p miunlock-war --
