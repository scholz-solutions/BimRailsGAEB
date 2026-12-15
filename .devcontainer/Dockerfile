FROM ghcr.io/astral-sh/uv:0.13.15 AS uv

FROM mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie

COPY --from=uv /uv /uvx /usr/local/bin/

ENV UV_TOOL_DIR=/opt/uv-tools \
    UV_TOOL_BIN_DIR=/usr/local/bin

RUN apt-get update && apt-get install -y --no-install-recommends libxml2-dev libclang-dev pkg-config patchelf \
    && rm -rf /var/lib/apt/lists/*

RUN --mount=type=bind,source=requirements-tools.txt,target=/tmp/requirements-tools.txt \
    xargs -n1 uv tool install --python /usr/bin/python3 < /tmp/requirements-tools.txt

RUN --mount=type=bind,source=tools,target=/tmp/tools \
    pin() { sed -n 's/^.* = "=\(.*\)"$/\1/p' "/tmp/tools/$1/Cargo.toml"; } \
    && curl -L --proto '=https' --tlsv1.2 -sSf \
        "https://github.com/cargo-bins/cargo-binstall/releases/download/v$(pin cargo-binstall)/cargo-binstall-$(uname -m)-unknown-linux-musl.tgz" \
    | tar -xz -C "${CARGO_HOME}/bin" cargo-binstall \
    && cargo binstall -y --disable-strategies compile \
        "cargo-nextest@$(pin cargo-nextest)" \
        "cargo-deny@$(pin cargo-deny)" \
        "cargo-shear@$(pin cargo-shear)" \
    && rm -rf "${CARGO_HOME}/registry" "${CARGO_HOME}/git" \
    && chown -R vscode:rustlang "${CARGO_HOME}" \
    && chmod -R g+w "${CARGO_HOME}"
