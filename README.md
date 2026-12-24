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
| `just test` | All tests |
| `just fuzz` | All tests with many more random documents |
| `just stubs` | Update the Python stubs after changes to what the Rust library exports |
| `just check` | Everything CI runs (lint, test, deny, shear) |

## Python

The crate `bindings/python` makes the library available in Python. The library
itself knows nothing of Python; PyO3 is a dependency of the bindings only.

- `build.rs` generates a class for each type of the model from its Rust source.
- `src/functions.rs` and `src/transform.rs` wrap the functions, `src/lib.rs` lists
  what the module exports.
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

## Layers

| Layer | Where | Task |
| --- | --- | --- |
| Import | `xml/read.rs` | GAEB XML becomes a document of the model |
| Model | `model`, `calc`, `transform` | Fields with annotations; editing, amounts and transformations |
| Export | `xml/write.rs` | The document becomes GAEB XML |

The model knows nothing of XML except the `gaeb` annotations of its fields. The
derive macro makes tables from them, which import and export interpret. So neither
has code for a certain field, and a new field needs only its annotations. The hook
`layers` fails if code of the model uses XML.

## Amounts

Whatever follows from other data is calculated: nobody can enter it, it is not read
from a file, and writing puts it into the file.

| Calculation | Fields |
| --- | --- |
| Quantity times unit price | total of an item |
| Percentage | markup items, VAT |
| Reduction by a percentage or an amount | discount on an item or a sum |
| Sum | categories, lot groups, bill, items that a markup applies to |
| Share | net total of each VAT rate and of each component of the unit prices |

```python
document = gaeb.edit(document, Price, change)
totals = document.bill_of_quantities.totals
print(totals.total_net, totals.vat_amount, totals.total_gross)  # Decimal
```

All results are rounded to the cent, a half cent away from zero. VAT is rounded
once for each rate, on the net total of all items with that rate, and not for each
item. Items that do not count, such as alternatives, have no total.

In Python every change of the document calculates anew; in Rust
`Document::calculate` does, and so do reading and writing. `calc` has the
calculations as building blocks that know nothing of GAEB. In the model, a field of
the type `Computed` is calculated, and `model/calculation.rs` says from what.

The amounts depend on nothing but the content of the document. A bid (84) has no
place for some of it: it does not say which items are alternatives and to which
items a markup applies. So the amounts of such a tender are right in the tender, also
after `take_over_bid`, but not in the bid alone.

## Transformations

A transformation makes a new document out of an old one. The model covers all
versions and phases, so there is no converter for each pair of them:

| Task | Rust | Python |
| --- | --- | --- |
| Another version or phase | `Convert` | `convert(document, version=…, phase=…)` |
| The answers of a bid (84) in the tender (83) | `TakeOverBid` | `take_over_bid(tender, bid)` |
| Change all values of a class | `Document::edit` | `edit(document, Price, change)` |
| Move, add or remove an entry of the bill | `Move`, `Insert`, `Remove` | `move_entry`, `insert_entry`, `remove_entry` |
| New numbers for all entries | `Renumber` | `renumber(document, step=10)` |

`Convert` leaves out what has no place in the version or phase and returns a `Loss`
for each such entry. The `gaeb` annotations of the model say what that is. It makes
nothing up: what the new phase requires in addition, such as the client of an order,
is up to the caller, and so are creation date and program.

The library reads, changes and writes, but it does not validate. So a document may be
incomplete while someone works on it, and can be saved and read again at any time.
`find` lists what is still open:

```python
# The bidder makes the tender a bid at once and still sees all descriptions.
work = gaeb.read_str(tender).__replace__(phase="84")
work = gaeb.edit(work, Item, add_price)
save(gaeb.write_string(work))  # and go on tomorrow

open_items = [
    item
    for item in gaeb.find(work, Item)
    if item.price is None and item.flags.not_offered is None
]

# At the end: what a bid has no place for, such as the descriptions, goes.
bid, losses = gaeb.convert(work, phase="84")
```

From the tender to the order:

```python
import bimrails_gaeb as gaeb
from bimrails_gaeb import Item, Price

# Bidder: the bid has the numbers of the items; the prices are up to the bidder.
bid, losses = gaeb.convert(tender, phase="84")
bid = gaeb.edit(bid, Item, lambda i: i.__replace__(price=Price(unit=prices[i.id])))

# Client: the prices go into the tender, which becomes the order.
order, losses = gaeb.convert(gaeb.take_over_bid(tender, bid), phase="86")
for loss in losses:
    print(loss)  # award.open_date: left out
```

In Rust, each `Fn(&mut Document)` is a `Transformation` too, and a slice of them
applies one after the other. So a new transformation needs no change of the library:

```rust
let rename = |document: &mut Document| {
    document.edit(|project: &mut Project| project.name = Some("New building".to_owned()));
};
let steps: [&dyn Transformation; 3] = [
    &TakeOverBid::new(bid)?,
    &rename,
    &Convert::to_phase(Phase::ContractAward),
];
let Transformed { document, losses } = steps.apply(tender)?;
```

## Tests

All tests are [Hypothesis](https://hypothesis.readthedocs.io) tests: they draw
GAEB files from the official XSDs and check rules that hold for every file.
Other tests are not allowed. [The README of the
tests](bindings/python/tests/README.md) lists them and says why each is there.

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
