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

# Update the Python stubs after changes to what the Rust library exports
stubs:
    uv run --no-sync maturin generate-stubs -m bindings/python/Cargo.toml --features stubs --out bindings/python/python

test: test-rust test-python

test-rust:
    cargo nextest run --workspace --exclude bimrails-gaeb-python
    cargo test --doc --workspace --exclude bimrails-gaeb-python

test-python:
    uv run pytest bindings/python

# Round trip with more random documents per version and phase than `test-python`
fuzz examples="2000" *args:
    uv run pytest bindings/python -k round_trip --examples {{ examples }} {{ args }}

deny:
    cargo deny check

shear:
    cargo shear

check: lint test deny shear

hooks:
    prek install
