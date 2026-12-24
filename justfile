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
    uv run pytest bindings/python

# Run all tests with more random documents per version and phase
fuzz examples="1000" *args:
    uv run pytest bindings/python --examples {{ examples }} {{ args }}

# Check licenses, sources and known vulnerabilities of the dependencies
deny:
    cargo deny check

# Find unused dependencies
shear:
    cargo shear

# Run everything that CI runs
check: lint test deny shear

# Install the Git hooks
hooks:
    prek install
