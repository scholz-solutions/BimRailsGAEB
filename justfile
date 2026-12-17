set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

sync:
    uv sync

dev *args:
    uv run --no-sync maturin develop --uv -m bindings/python/Cargo.toml {{ args }}

fmt:
    cargo fmt --all
    -prek run --all-files ruff-check ruff-format rumdl-check tombi-format

lint:
    prek run --all-files

test: test-rust test-python

# K16: every check with all features and without the default features.
test-rust:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo clippy -p bimrails-gaeb --all-targets --no-default-features -- -D warnings
    cargo test --workspace --all-features
    cargo test -p bimrails-gaeb --no-default-features
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc -p bimrails-gaeb --no-deps --no-default-features

test-python:
    uv run pytest verification/test_api.py

# Regenerate the models from the official XSDs.
codegen *args:
    uv run python codegen/fetch.py target/gaeb-data codegen/schemas.tsv
    uv run python codegen/rust.py target/gaeb-data {{ args }}

verify *args:
    uv run python codegen/fetch.py target/gaeb-data codegen/schemas.tsv verification/samples.tsv
    uv run pytest verification {{ args }}

deny:
    cargo deny check

# K14: the license texts of the Rust crates the wheel links, shipped with it.
licenses *args:
    python3 codegen/licenses.py {{ args }}

shear:
    cargo shear

check: lint test deny shear

hooks:
    prek install
