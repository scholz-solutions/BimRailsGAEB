# Contributing

Everyone who takes part follows the [code of conduct](.github/CODE_OF_CONDUCT.md).

## Setup

The easiest way is the dev container: open the repository in VS Code and choose
*Reopen in Container*. It installs all tools except `cargo-deny`, builds the Python extension and sets up
the Git hooks.

Without the container, install [rustup](https://rustup.rs) and
[uv](https://docs.astral.sh/uv/), then run:

```bash
xargs -n1 uv tool install < .devcontainer/requirements-tools.txt  # prek and just
just sync   # Python environment; builds the extension
just hooks  # Git hooks
```

After a change to the Rust dependencies, run `just deny` too. It needs
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny): `cargo install --locked cargo-deny`.

## Making a change

[docs/architecture.md](docs/architecture.md) shows where to find what. `just` lists all
commands. You will need these most often:

```bash
just dev    # rebuild the Python extension after a change to the Rust code
just stubs  # regenerate _core.pyi after a change to the API or its documentation
just fmt    # format everything
just check  # run all hooks and tests
```

Please do not add phases that GAEB publishes only as beta. The
[domain documentation](docs/gaeb-schema/README.md#beta-phases) explains why.

If you add an entity or a reference to the model, update the diagram in
[docs/model/README.md](docs/model/README.md) too. No check reports it when it is out of
date.

## Tests

All tests are [Hypothesis](https://hypothesis.readthedocs.io) tests that draw files
from the official schemas. Please do not add tests with handwritten examples. The only one is
[the house of Max Mustermann](examples/family_house/README.md) (`just example`), a renovation that uses every kind of document. If you add a kind, give it a place in the story. The
[README of the tests](bindings/python/tests/README.md) explains this rule, describes
each test and shows how to run a part of them and how to reproduce a failure.
