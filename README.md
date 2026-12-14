# BimRailsGAEB

Rust library for GAEB data with Python bindings (PyO3 + maturin).

| Path | Content |
| --- | --- |
| `crates/bimrails-gaeb` | Rust core library |
| `bindings/python` | Python package `bimrails_gaeb` (native module `_core`) |

## Reading and validating an instance

The current API retains the original UTF-8 bytes even on parse errors.
Inspect diagnostics before using the detected identity. The caller selects
a trusted entry XSD with its companion files from the official release.
Validation reports schema violations independently of the identity checks.

```python
from pathlib import Path
from bimrails_gaeb import Document, Schema

doc = Document(Path("example.X83").read_bytes())
if not doc.diagnostics:
    print(doc.version, doc.phase, doc.family)
schema = Schema(Path("GAEB_DA_XML_83_3.3_2021-05.xsd"))
for issue in [*doc.diagnostics, *schema.validate(doc)]:
    print(issue.code, issue.line, issue.column, issue.message)
assert doc.to_bytes() == Path("example.X83").read_bytes()
```

Use `Document::read`, `Document::as_bytes`, `Schema::compile` and
`Schema::validate` from Rust. See the [verification guide](verification/README.md)
for independent tests, inputs and limitations. The current reader and validator
are an initial implementation. Full domain conformance is still in progress.

## Checking prices

`Document.check_rules()` currently checks free quantities in requests,
prices on non-offered positions and the sum of price components. Use
`Document.item_amounts()` for ordinary unit-price items in source order.
The return value contains each item ID and a Decimal amount, or None
when pricing data is unavailable. It excludes markup items. It does not
represent the contract sum.

```python
from decimal import Decimal
from bimrails_gaeb import line_amounts

amounts = line_amounts(Decimal("73.789"), Decimal("9.77"), Decimal("1.5"))
assert amounts.after_discount == Decimal("710.11")
```

Java is a verification dependency only. Neither the Python wheel nor the
Rust library starts a JVM.

## Checking a bid and comparing prices

Use `request.check_bid(response)` on an X83 and X84. It checks project and
bill names, hierarchy, position order, bidder comments, quantities and
numbered bidder text complements (3.2 and later). It matches positions
by category path, item number and index. Check each document's schema and
business diagnostics separately.

```python
from bimrails_gaeb import bid_subtotal

rows = request.compare_bids([first_bid, second_bid])
first_subtotal = bid_subtotal(rows, 0, [])
second_category = bid_subtotal(rows, 1, ["001", "002"])
```

The comparison calculates contributions from quantities and prices. It
includes percentage surcharges on all or marked preceding items in a
category. A missing operand or a surcharge with an explicit reference list
leaves the contribution and affected subtotals open. A subtotal excludes
category and bill discounts and VAT. The current matcher requires the same
spelling of individual OZ parts and one unambiguous bill.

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
| `just check` | Everything CI runs (lint, test, deny, shear) |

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
