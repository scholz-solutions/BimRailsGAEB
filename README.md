# BimRailsGAEB

Rust library for GAEB data with Python bindings (PyO3 + maturin).

| Path | Content |
| --- | --- |
| `crates/bimrails-gaeb` | Rust core library |
| `crates/bimrails-gaeb-derive` | Derive macro for the `gaeb` annotations of the model |
| `bindings/python` | Python package `bimrails_gaeb` (native module `_core`) |
| `docs/model` | [Diagram of the model](docs/model/README.md): entities, value objects and how they relate |
| `docs/gaeb-schema` | [Domain documentation](docs/gaeb-schema/README.md) of GAEB DA XML |

## Development setup

Open the repository in the dev container (VS Code: *Reopen in Container*).
The container provides the pinned Rust toolchain, uv, prek, just and the
Rust CLI tools; `postCreateCommand` runs `uv sync` and installs the Git hooks.

Outside the container you need [rustup](https://rustup.rs),
[uv](https://docs.astral.sh/uv/) and the tools from
[.devcontainer/requirements-tools.txt](.devcontainer/requirements-tools.txt),
then:

```bash
uv tool install prek==0.6.1 && uv tool install rust-just==1.59.0
uv sync      # Python env with pytest, ty, maturin; builds the extension
just hooks   # install the Git hooks
```

## Everyday commands

| Command | What it does |
| --- | --- |
| `just` | List all recipes |
| `just dev` | Rebuild the Python extension after Rust changes |
| `just fmt` | Format Rust, Python, TOML and Markdown |
| `just lint` | All prek hooks on all tracked files: clippy, ruff, ty, complexipy, import-linter, tombi, rumdl, typos |
| `just test` | nextest, Rust doctests and pytest |
| `just fuzz` | The round trip test with 2000 instead of 150 documents per version and phase |
| `just stubs` | Update the Python stubs after changes to what the Rust library exports |
| `just model-docs` | Update the diagram in `docs/model` after changes to the model |
| `just check` | Everything CI runs (lint, test, deny, shear) |

## Python

The crate `bindings/python` makes the library available in Python. The library
itself knows nothing of Python; PyO3 is a dependency of the bindings only.

- `build.rs` generates a class for each type of the model from its Rust source.
- `src/functions.rs` wraps the functions, `src/lib.rs` lists what the module
  exports.
- `just stubs` generates `_core.pyi` from the compiled module. It shows the
  whole Python API with types and documentation. CI fails if it is out of date.

| Rust | Python |
| --- | --- |
| struct | immutable class; the constructor takes the fields as keywords |
| enum with content, e.g. `Entry` | a class for each variant: `Entry.Item(item)` |
| value list, e.g. `YesNo`, `Phase` | `str` with the text of the XML: `"Yes"`, `"83"` |
| `Vec`, array | `tuple` |
| field `class`, `from` | `class_`, `from_`, as they are keywords |
| `Error` | `ValueError` |

```python
import bimrails_gaeb as gaeb

document = gaeb.read_str(xml)
creation = document.creation.__replace__(software="My program")
document = document.__replace__(creation=creation)  # copy.replace in Python 3.13
xml = gaeb.write_string(document)
```

Reading a field copies it, so objects are immutable: with mutable ones, a change
to `document.project.name` would be lost without an error. For the same reason
keep `bill.content` in a variable instead of reading it in every step of a loop.

The functions release the GIL, so other Python threads run while Rust reads or
writes. In `asyncio`, call them in a thread to keep the event loop running:

```python
document = await asyncio.to_thread(gaeb.read_str, xml)
```

## Round trip test

`bindings/python/tests/test_round_trip.py` generates GAEB files with
[Hypothesis](https://hypothesis.readthedocs.io) for every version and phase,
reads them, builds each document again from its fields in Python, writes it, and
compares the output with the canonical input byte for byte. The only difference allowed is the white space around texts, which
`read_str` drops. The files are drawn from the official XSDs, which the first
run downloads from gaeb.de into the pytest cache.

In CI every run draws the same files, local runs draw new ones. A deeper run
is manual: `just fuzz` takes about half an hour, `just fuzz 5000` draws more
documents, and `just fuzz 5000 -k 3.4-2026-09-X83` tests one phase.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

The GAEB DA XML schemas and specifications are published by the GAEB and are
copyrighted by DIN Deutsches Institut für Normung e. V. They are not part of
this repository and not covered by its license.
