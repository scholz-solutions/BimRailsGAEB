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

# Update the diagram of the model in docs/model
model-docs:
    UPDATE_DOCS=1 cargo test -p bimrails-gaeb --lib docs_show_the_current_model

test: test-rust test-python

test-rust:
    cargo nextest run --workspace --no-tests=warn
    cargo test --doc --workspace --exclude bimrails-gaeb-python

test-python:
    uv run pytest bindings/python

deny:
    cargo deny check

shear:
    cargo shear

check: lint test deny shear

hooks:
    prek install
