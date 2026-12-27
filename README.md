# BimRailsGAEB

Read, edit and write GAEB DA XML files in Python and Rust.

[GAEB DA XML](https://www.gaeb.de) is the format in which the German construction
industry exchanges bills of quantities (Leistungsverzeichnisse). BimRailsGAEB
supports versions 3.1 to 3.4 and the phases 80 to 87, from the first specification of
the works to the order confirmation. A phase is the number that GAEB gives a kind of
document: 83 is a tender, 84 a bid and 86 an order. It also supports the files that go
with a bill of quantities
([not every version has every phase](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/guide.md#versions-and-kinds-of-documents)):

- the costs of a project (phase 51) and construction cost catalogues (phase 50)
- the calculation of the prices (phase 52)
- the quantity determination (phase 31), which records the work that was carried out
- the invoice (phases 89 and 89B)
- time contracts with given prices (phases 83Z, 84Z and 86ZR) and the call orders
  under them (phase 86ZE)
- the orders of articles from a wholesaler (phases 93, 94, 96 and 97)

It can:

- change prices, quantities and texts, and move, add or renumber items
- calculate totals, discounts, markups, VAT and measured quantities
- create the next document from those you have, for example the order from tender and bid,
  or the invoice from the order and the measured quantities
- compare the prices of several bids
- list what is missing or wrong in a document for its version and kind
- convert files between versions

It also reads files with mistakes, and does not contain the official GAEB schemas. Phases that
GAEB publishes as beta are [not supported on
principle](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/gaeb-schema/README.md#beta-phases).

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

This example reads a tender and several bids, prints the total of each bid and creates the
order for the lowest one:

```python
from pathlib import Path

import bimrails_gaeb as gaeb


def read(path: Path) -> gaeb.Document:
    return gaeb.Document.from_xml(path.read_bytes())


bids = [read(path) for path in Path("bids").glob("*.x84")]
package = gaeb.WorkPackage([read(Path("tender.x83")), *bids])
for offer in package.compare_bids().offers:
    print(offer.bidder, offer.total_net)

lowest = min(bids, key=lambda bid: bid.bill_of_quantities.totals.total_net)
order, changes = package.create_order(lowest)
Path("order.x86").write_bytes(order.to_xml())
```

A bid contains prices but no texts, so `create_order` combines it with the tender in the
package. `order.notices()` lists what is still missing or wrong. Before you send a file to
anyone,
[enter the name of your own program](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/guide.md#read-change-and-write-a-file),
as GAEB requires.

## Documentation

- [User guide](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/guide.md): the functions with examples, also for Rust
- [Python API](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/bindings/python/python/bimrails_gaeb/_core.pyi): all classes with
  their types; `edit`, `find_all` and `Error` are in
  [`__init__.py`](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/bindings/python/python/bimrails_gaeb/__init__.py)
- [Model](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/model/README.md): diagram of the entities and their relations
- [GAEB DA XML](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/gaeb-schema/README.md): the processes, phases and terms of the
  standard
- [The house of Max Mustermann](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/examples/family_house/README.md): a renovation
  that uses every kind of document, as a Python program
- [Architecture](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/docs/architecture.md): how the code is organised

## Contributing

[CONTRIBUTING.md](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/CONTRIBUTING.md) explains the development setup and the rules for
tests. Please report security problems as described in the
[security policy](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/.github/SECURITY.md).
Everyone who takes part follows the [code of conduct](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/.github/CODE_OF_CONDUCT.md). The
[accessibility statement](https://github.com/scholz-solutions/BimRailsGAEB/blob/main/.github/ACCESSIBILITY.md) lists known barriers and says how to
report others.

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
