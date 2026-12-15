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

test-rust:
    cargo test --workspace

test-python:
    uv run pytest verification/test_api.py

verify *args:
    uv run python verification/fetch.py target/gaeb-data
    uv run pytest verification {{ args }}

deny:
    cargo deny check

shear:
    cargo shear

check: lint test deny shear

hooks:
    prek install
