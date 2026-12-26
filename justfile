set shell := ["bash", "-euo", "pipefail", "-c"]

# List all recipes
default:
    @just --list

# Set up the Python environment and build the extension
sync:
    uv sync

# Rebuild the Python extension after changes to the Rust code
dev *args:
    uv run --no-sync maturin develop --uv -m bindings/python/Cargo.toml {{ args }}

# Format Rust, Python, TOML and Markdown
fmt:
    cargo fmt --all
    -prek run --all-files ruff-check ruff-format rumdl-check tombi-format

# Run all hooks on all files
lint:
    prek run --all-files

# Regenerate the Python stubs after changes to the Rust API or its documentation
stubs:
    uv run --no-sync maturin generate-stubs -m bindings/python/Cargo.toml --features stubs --out bindings/python/python

# Run all tests
test:
    cargo test --doc
    uv run pytest bindings/python
    uv run python examples/old_schoolhouse

# Run all tests with more random documents per version and phase
fuzz examples="1000" *args:
    uv run pytest bindings/python --examples {{ examples }} {{ args }}

# Tell the story of a renovation, from the first estimate to maintenance
example:
    uv run python examples/old_schoolhouse

# Check licenses, sources and known vulnerabilities of the dependencies
deny:
    cargo deny check

# Run all hooks and all tests
check: lint test

# Install the Git hooks
hooks:
    prek install
