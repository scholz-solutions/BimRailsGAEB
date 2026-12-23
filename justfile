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

# Update the Python stubs after changes to what the Rust library exports
stubs:
    uv run --no-sync maturin generate-stubs -m bindings/python/Cargo.toml --features stubs --out bindings/python/python

test:
    uv run pytest bindings/python

# The same tests with more random documents per version and phase
fuzz examples="1000" *args:
    uv run pytest bindings/python --examples {{ examples }} {{ args }}

deny:
    cargo deny check

shear:
    cargo shear

check: lint test deny shear

hooks:
    prek install
