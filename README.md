# BimRailsGAEB

Rust crate `bimrails-gaeb` and Python module `bimrails_gaeb` for GAEB DA XML 3.1–3.4,
the exchange format for bills of quantities, bids, contracts, orders and invoices
in German construction. Full conformance is in progress.

```python
from pathlib import Path
from bimrails_gaeb import Document, Schema

doc = Document(Path("example.X83").read_bytes())
if not doc.diagnostics:
    schema = Schema(Path("GAEB_DA_XML_83_3.3_2021-05.xsd"))
    print(doc.version, doc.phase, schema.validate(doc), doc.check_rules())
```

`to_bytes()` returns the input of a document that was only read, even on
errors. Edited, converted and derived documents keep all content the change
does not touch, measured as Canonical XML 2.0 without comments, not byte for
byte. Use trusted local schemas
with their companion files. Validation ignores schema hints in the input.
`convert("3.3")` selects the latest release for that phase. Review `losses` and `open`, then validate the target document.
X83/X84 subtotals exclude category and bill discounts and VAT.

```rust
use bimrails_gaeb::{Document, Model};

let document = Document::read(&std::fs::read("example.X83")?);
if let Model::Award(bill) = document.model()? {
    println!("{} positions", bill.model().lines().len());
}
```

## Development

Use the dev container or install [rustup](https://rustup.rs),
[uv](https://docs.astral.sh/uv/) and the [pinned tools](.devcontainer/requirements-tools.txt).
Building the libxml2 adapter (the opt-in `libxml` feature of the Rust crate,
enabled by the Python bindings) needs libxml2 headers, pkg-config and libclang.
Run `uv sync` and `just hooks` once. `just` lists the available commands.

[ARCHITECTURE.md](ARCHITECTURE.md) explains how the code is organized.
Run `just check` for routine checks. `just verify` runs the [schema suite](verification/README.md)
and requires the .NET 10 SDK.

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
