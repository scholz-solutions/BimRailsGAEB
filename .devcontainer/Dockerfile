FROM ghcr.io/astral-sh/uv:0.14.0 AS uv

FROM mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie

COPY --from=uv /uv /uvx /usr/local/bin/

ENV UV_TOOL_DIR=/opt/uv-tools \
    UV_TOOL_BIN_DIR=/usr/local/bin

RUN --mount=type=bind,source=requirements-tools.txt,target=/tmp/requirements-tools.txt \
    xargs -n1 uv tool install --python /usr/bin/python3 < /tmp/requirements-tools.txt
