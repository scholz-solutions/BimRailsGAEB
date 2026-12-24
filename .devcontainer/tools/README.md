# Rust CLI tool pins

Each directory pins the version of one tool that the dev container installs with
cargo-binstall. CI reads the same versions.

These are not real crates. The manifests exist so that Dependabot can update the
versions. Each tool has its own manifest because their dependencies cannot be
resolved together.
