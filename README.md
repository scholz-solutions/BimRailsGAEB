# BimRailsGAEB

Read, edit and write GAEB DA XML files in Python and Rust.

[GAEB DA XML](https://www.gaeb.de) is the format in which the German construction
industry exchanges bills of quantities (Leistungsverzeichnisse). BimRailsGAEB
supports versions 3.1 to 3.4 and the phases 80 to 87, from the first description of
the works to the order confirmation. It also supports the files that go with a bill:

- the costs of a project (phase 51) and construction cost catalogues (phase 50)
- the calculation of the prices (phase 52)
- the quantity determination (phase 31), which records the work that was carried out
- the invoice (phase 89), and the supplement to an electronic invoice (phase 89B)

And it supports the trade phases 93, 94, 96 and 97, in which a trade business orders
articles from a wholesaler, from the price inquiry to the order confirmation.

It can:

- change prices, quantities and texts, and move, add or renumber items
- calculate totals, discounts, markups and VAT, also of cost determinations
- calculate the measured quantities from the rows of a quantity determination
- convert files between versions and phases, for example a tender into a bid

It does not check files against the official GAEB schemas, and it does not support
time contracts (83Z to 86ZE). Phases that GAEB publishes as beta are
[not supported on principle](docs/gaeb-schema/README.md#beta-phases).

## Installation

There is no release yet, so both packages are built from source. This requires
[Rust](https://rustup.rs) 1.100 or later. The Python package needs Python 3.11 or later:

```bash
pip install "git+https://github.com/scholz-solutions/BimRailsGAEB#subdirectory=bindings/python"
```

For Rust, add the crate to `Cargo.toml`:

```toml
[dependencies]
bimrails-gaeb = { git = "https://github.com/scholz-solutions/BimRailsGAEB" }
```

## Usage

This example reads a cost estimate (phase 82), raises all prices by 3 %, prints the
new total and turns the estimate into a tender (phase 83), which contains no prices:

```python
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb

estimate = gaeb.read_str(Path("estimate.x82").read_text(encoding="utf-8"))


def increase(price: gaeb.Price) -> gaeb.Price:
    if price.unit is None:
        return price
    return price.__replace__(unit=f"{Decimal(price.unit) * Decimal('1.03'):.2f}")


estimate = gaeb.edit(estimate, gaeb.Price, increase)
print(estimate.bill_of_quantities.totals.total_net)

tender, losses = gaeb.convert(estimate, phase="83")
Path("tender.x83").write_text(gaeb.write_string(tender), encoding="utf-8")
```

`losses` lists everything that was left out, here the prices and VAT rates. The
[user guide](docs/guide.md) covers the other functions and the Rust API.

## Documentation

- [User guide](docs/guide.md): how to edit, calculate and convert files
- [Python API](bindings/python/python/bimrails_gaeb/_core.pyi): all classes and
  functions with their types
- [Model](docs/model/README.md): diagram and list of all types
- [GAEB DA XML](docs/gaeb-schema/README.md): the processes, phases and terms of the
  standard
- [Architecture](docs/architecture.md): how the code is organised

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) explains the development setup and the rules for
tests. Please report security problems as described in the
[security policy](.github/SECURITY.md).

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
