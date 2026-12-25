# Contributing

## Setup

The easiest way is the dev container: open the repository in VS Code and choose
*Reopen in Container*. It installs all tools, builds the Python extension and sets up
the Git hooks.

Without the container, install [rustup](https://rustup.rs) and
[uv](https://docs.astral.sh/uv/), then run:

```bash
xargs -n1 uv tool install < .devcontainer/requirements-tools.txt  # prek and just
just sync   # Python environment; builds the extension
just hooks  # Git hooks
```

`just deny` and `just shear` also need
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and
[cargo-shear](https://github.com/Boshen/cargo-shear). CI uses the versions pinned in
[.devcontainer/tools](.devcontainer/tools).

## Making a change

[docs/architecture.md](docs/architecture.md) shows where to find what. `just` lists all
commands. You will need these most often:

```bash
just dev    # rebuild the Python extension after a change to the Rust code
just stubs  # regenerate _core.pyi after a change to the API or its documentation
just fmt    # format everything
just check  # run everything that CI runs
```

Please do not add phases that GAEB publishes only as beta. The
[domain documentation](docs/gaeb-schema/README.md#beta-phases) explains why.

If you change the types of the model or their documentation, update
[docs/model/README.md](docs/model/README.md) too. It is written by hand, and no check
reports it when it is out of date.

## Tests

`just test` takes a few minutes. The first run downloads the official schemas from
gaeb.de.

All tests are [Hypothesis](https://hypothesis.readthedocs.io) tests that draw files
from these schemas. Please do not add tests with handwritten examples. The
[README of the tests](bindings/python/tests/README.md) explains this rule, describes
each test and shows how to reproduce a failure.
