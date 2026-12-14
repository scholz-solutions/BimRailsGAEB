# Rust CLI tool pins

Each directory pins one tool installed in the dev container image via
cargo-binstall. The manifests exist only so that Dependabot (cargo) can
update the versions; one manifest per tool because the tools' dependency
trees cannot be resolved together.
