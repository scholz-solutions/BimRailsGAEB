# BimRailsGAEB

Read, edit and write GAEB DA XML files in Python and Rust.

[GAEB DA XML](https://www.gaeb.de) is the format in which the German construction
industry exchanges bills of quantities (Leistungsverzeichnisse). BimRailsGAEB
supports versions 3.1 to 3.4 and the phases 80 to 87, from the first description of
the works to the order confirmation, and the files that go with a bill
([not every version has every phase](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/guide.md#convert-to-another-version-or-phase)):

- the costs of a project (phase 51) and construction cost catalogues (phase 50)
- the calculation of the prices (phase 52)
- the quantity determination (phase 31), which records the work that was carried out
- the invoice (phases 89 and 89B)
- time contracts with given prices (phases 83Z, 84Z and 86ZR) and the individual orders
  under them (phase 86ZE)
- the orders of articles from a wholesaler (phases 93, 94, 96 and 97)

It can:

- change prices, quantities and texts, and move, add or renumber items
- calculate totals, discounts, markups, VAT and measured quantities
- convert files between versions and phases, for example a tender into a bid

It does not check files against the official GAEB schemas. Phases that GAEB publishes as
beta are [not supported on principle](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/gaeb-schema/README.md#beta-phases).

## Installation

There is no release yet, so both packages are built from source. This requires
[Rust](https://rustup.rs) 1.88 or later. The Python package needs Python 3.11 or later:

```bash
pip install "git+https://github.com/scholz-solutions/BimRailsGAEB#subdirectory=bindings/python"
```

For Rust, add the crate to `Cargo.toml`:

```toml
[dependencies]
bimrails-gaeb = { git = "https://github.com/scholz-solutions/BimRailsGAEB" }
```

## Usage

This example reads a cost estimate (phase 82), raises the unit prices by 3 %, prints
the new total and turns the estimate into a tender (phase 83), which contains no prices:

```python
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb

estimate = gaeb.from_xml(Path("estimate.x82").read_bytes())


def increase(price: gaeb.Price) -> gaeb.Price:
    if price.unit is None:
        return price
    return price.__replace__(unit=f"{Decimal(price.unit) * Decimal('1.03'):.2f}")


estimate = gaeb.edit(estimate, gaeb.Price, increase)
print(estimate.bill_of_quantities.totals.total_net)

tender, changes = gaeb.convert(estimate, phase="83")
Path("tender.x83").write_bytes(gaeb.to_xml(tender))
```

`changes` lists what was left out, here the prices, the VAT rates and the name of
the program that wrote the estimate. `gaeb.notices(tender)` lists what is still missing or
wrong. Before you send a file to anyone,
[enter the name of your own program](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/guide.md#read-change-and-write-a-file),
as GAEB requires.

## Documentation

- [User guide](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/guide.md): the functions with examples, also for Rust
- [Python API](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/bindings/python/python/bimrails_gaeb/_core.pyi): all classes and
  functions with their types
- [Model](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/model/README.md): diagram of the entities and their relations
- [GAEB DA XML](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/gaeb-schema/README.md): the processes, phases and terms of the
  standard
- [Architecture](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/architecture.md): how the code is organised

## Contributing

[CONTRIBUTING.md](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/CONTRIBUTING.md) explains the development setup and the rules for
tests. Please report security problems as described in the
[security policy](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/.github/SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

The GAEB DA XML schemas and specifications are published by the GAEB and are
copyrighted by DIN Deutsches Institut für Normung e. V. They are not part of
this repository and not covered by its license.
