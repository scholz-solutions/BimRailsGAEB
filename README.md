# BimRailsGAEB

Rust crate `bimrails-gaeb` and Python module `bimrails_gaeb` for GAEB DA XML 3.1–3.4.
Full conformance is in progress.

```python
from pathlib import Path
from bimrails_gaeb import Document, Schema

doc = Document(Path("example.X83").read_bytes())
schema = Schema(Path("GAEB_DA_XML_83_3.3_2021-05.xsd"))
if not doc.diagnostics:
    print(doc.version, doc.phase, schema.validate(doc), doc.check_rules())
```

`to_bytes()` preserves the input even on errors. Supply a trusted local schema
with its companion files. `convert("3.3")` selects the latest release for
that phase. Review `losses` and `open`, then validate the target document.
X83/X84 subtotals exclude category and bill discounts and VAT.

## Development

Use the dev container or install [rustup](https://rustup.rs),
[uv](https://docs.astral.sh/uv/) and the [pinned tools](.devcontainer/requirements-tools.txt).
Run `uv sync` and `just hooks` once. `just` lists the available commands.

Run `just check` for routine checks. Only the [independent verification suite](verification/README.md)
requires the .NET 10 SDK.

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
