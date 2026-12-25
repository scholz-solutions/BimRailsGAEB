# User guide

The examples are in Python. The Rust API has the same functions; the differences are
described [at the end](#rust).

- [Read, change and write a file](#read-change-and-write-a-file)
- [Find and edit values](#find-and-edit-values)
- [Amounts](#amounts)
- [Measured quantities](#measured-quantities)
- [Costs of a project](#costs-of-a-project)
- [Calculation of the prices](#calculation-of-the-prices)
- [Invoices](#invoices)
- [Orders in the trade](#orders-in-the-trade)
- [Change the structure of a bill](#change-the-structure-of-a-bill)
- [Convert to another version or phase](#convert-to-another-version-or-phase)
- [From the tender to the order](#from-the-tender-to-the-order)
- [Work on a bid over several days](#work-on-a-bid-over-several-days)
- [Python details](#python-details)
- [Rust](#rust)

## Read, change and write a file

`from_xml` turns the bytes of a file into a `Document`, and `to_xml` turns it back into
XML:

```python
import bimrails_gaeb as gaeb

document = gaeb.from_xml(xml)
creation = document.creation.__replace__(software="My program")
document = document.__replace__(creation=creation)
xml = gaeb.to_xml(document)
```

All objects are immutable. `__replace__` returns a copy with other values; from
Python 3.13 on, you can write `copy.replace(document, creation=creation)` instead.

`from_xml` accepts as much as possible, including files with small errors in the XML such
as control characters or a `&` that is not escaped. It raises a `gaeb.Error` if the file
is truncated, or if its version or phase is missing or unknown.

Elements and attributes that are not part of GAEB DA XML, such as those of a vendor, are
ignored. They are missing when the document is written again.

The library does not validate. You can save a document that is still incomplete, or
that contains more than its phase allows, and read it again later.

## Find and edit values

Items are nested in categories, such as lots and titles, so you rarely want to walk through the bill
yourself. `find_all` returns all values of a class, wherever they are in the document:

```python
without_price = [
    item for item in gaeb.find_all(document, gaeb.Item) if item.price is None
]
```

`edit` replaces them:

```python
def remove_discount(price: gaeb.Price) -> gaeb.Price:
    return price.__replace__(discount_percent=None)


document = gaeb.edit(document, gaeb.Price, remove_discount)
```

## Amounts

Totals are always calculated, never entered. This also applies to totals in a file you
read: if the sender calculated something else, the amounts will differ.

```python
totals = document.bill_of_quantities.totals
print(totals.total_net, totals.vat_amount, totals.total_gross)
```

Amounts are of the type `Decimal`. An amount is `None` if it cannot be calculated, for
example because a price is not a number.

| Amount | Calculation |
| --- | --- |
| Item | quantity × unit price, less the discount |
| Markup item | percentage of the items it applies to, less the discount |
| Category, lot group, bill | sum of the content, less the discount, or the agreed lump sum |
| VAT | percentage of the net total for each VAT rate |

Every result is rounded to the cent, with half a cent rounded away from zero. VAT is
rounded once per rate and not per item.

Alternatives and provisional items without total count only if they are awarded.

Amounts are calculated for a whole document. An item or another part that you create or
change has none until you put it into a document.

> [!IMPORTANT]
> Do not rely on the totals of a bid (84) if the tender contains alternatives,
> provisional items or markup items. A bid does not say which items these are, so the
> library cannot take it into account. Combine the bid with its tender first, using
> [`take_over_bid`](#from-the-tender-to-the-order).

## Measured quantities

A quantity determination (Mengenermittlung) shows how much of each item was built and how
this was measured. It is a file of its own (phase 31) or part of a bill of quantities.
Each item has rows that contain a small calculation, for example length × width of a wall.

GAEB prescribes the format of these rows: 80 characters in fixed columns, defined by the
rules REB 23.003 for electronic construction billing (Regelungen für die elektronische
Bauabrechnung). The library calculates the quantity from them and never takes it from
the file:

```python
for item in gaeb.find_all(document, gaeb.Item):
    if item.quantity_determination is not None:
        print(item.number, item.quantity_determination.quantity)
```

`quantity` has three decimals. It is `None` if a row does not follow the rules, for
example because it refers to a row that does not exist or contains `3 * -4` instead of
`3 * (-4)`. A written file then contains no quantity for this item. If no row contains a
calculation, the library keeps the quantity from the file or the one you set.

The rows can refer to rows of other items. Attached files, such as photos and drawings,
are in `document.bill_of_quantities.attachments`.

## Costs of a project

A cost determination (Kostenermittlung, phase 51) contains the costs of a construction
project by building elements, for example by DIN 276. A construction cost catalogue
(Baukostenkatalog, phase 50) has the same structure but belongs to no project. Both can
contain bills of quantities whose items the elements refer to:

```python
costs = document.cost_determination
print(costs.totals.total_net, costs.totals.total_gross)
for element in gaeb.find_all(document, gaeb.CostElement):
    print(element.number, element.total)
```

| Amount | Calculation |
| --- | --- |
| Element | quantity × unit price, plus the markup; without them, the sum of the elements in it |
| Section, cost determination | sum of the content, less the discount, or the agreed lump sum |
| Item that a reference changes (`AddItem`) | the values of the reference, and those of the item for the rest |
| Property | result of its formula, e.g. `2.5*(3+4)` |

The library keeps the total of an element or the value of a property that is in the file
or that you set only if there is nothing to calculate it from.

GAEB does not define how the unit price of an element follows from its references and
their share in percent. The library therefore leaves both as they are.

GAEB has two ways to write the numbers. In 50.1 and 51.1, every level has only its own
part (`number`); in 50.2 and 51.2, it has the full number (`full_number`), such as
`133.0.1`. `convert` changes one into the other. If a cost determination has a single bill
of quantities, `convert` also turns it into a file with this bill, and back.

## Calculation of the prices

A calculation (Kalkulationsdaten, phase 52) is a bill of quantities with the costs behind
the prices. The items have cost approaches (Kostenansätze), which refer to the cost types
(Kostenarten) of the bill, such as wages or material:

```python
for kind in document.bill_of_quantities.cost_types:
    print(kind.key, kind.total)
for approach in gaeb.find_all(document, gaeb.CostApproach):
    print(approach.cost_type, approach.cost_per_unit)
```

`total` is the sum over all items that count, each with its quantity. `cost_per_unit` is
value × output ÷ quantity, as GAEB defines it. Neither is in the file.

## Invoices

An invoice (Rechnung, phase 89) contains the bill of quantities with the billed quantities
and an `Invoice` with the rest. Phase 89B supplements an electronic invoice of another
format, such as XRechnung. It has the same bill, but only the number of that invoice, the
issuer and the period of the work:

```python
def bill(item: gaeb.Item) -> gaeb.Item:
    return item.__replace__(billed_quantity=measured[item.id])


invoice, losses = gaeb.convert(gaeb.edit(order, gaeb.Item, bill), phase="89")
invoice = invoice.__replace__(
    invoice=gaeb.Invoice(number="2026-17", kind="final account")
)
print(invoice.bill_of_quantities.totals.total_net)
```

The library calculates the amounts of the bill from the billed quantities. All items
count, also alternatives and provisional items, because an invoice contains only work that
was done.

You have to fill in the total of the invoice and the `shares` that lead to it, such as
retentions and earlier payments. The client defines how they are calculated.

## Orders in the trade

In the phases 93, 94, 96 and 97, a trade business inquires about articles, gets a
quotation, orders and gets a confirmation. These files have no bill of quantities but an
order with a flat list of articles. All four phases have the same content, so a quotation
is the inquiry with prices:

```python
inquiry = gaeb.from_xml(Path("inquiry.x93").read_bytes())


def offer(item: gaeb.OrderItem) -> gaeb.OrderItem:
    return item.__replace__(net_price=prices[item.article_number])


quotation = gaeb.edit(inquiry, gaeb.OrderItem, offer)
quotation, losses = gaeb.convert(quotation, phase="94")
```

Keep the `id` and the `references` of the articles: with them, the other side finds the
items of its own file and of its bill of quantities.

The library calculates no totals of an order, because GAEB does not define whether a net
price is for one unit or for the whole item. The
[domain documentation](gaeb-schema/processes/trade.md#prices) explains this. `convert`
does not turn a bill of quantities into an order either.

## Change the structure of a bill

Entries are addressed by their identifier (`id`), not by their number:

```python
document = gaeb.move_entry(document, item_id, into=category_id)
document = gaeb.insert_entry(document, gaeb.Entry.Item(new_item), before=item_id)
document = gaeb.remove_entry(document, other_id)
document = gaeb.renumber(document, step=10)
```

These functions work on `document.bill_of_quantities`, not on the bills in a cost
determination. Without `before` or `into`, an entry goes to the end of the top level.
Moving and inserting do not change any numbers; `renumber` assigns new ones to all
entries.

Renumber only before you send the bill to anyone. GAEB requires the numbers of a tender
to stay the same in the bid, and those of an order up to the invoice.

## Convert to another version or phase

```python
document, losses = gaeb.convert(document, version="3.2", phase="83")
for loss in losses:
    print(loss)  # e.g. "project.id: left out"
```

`convert` leaves out what the target does not allow and lists it in `losses`. You can
give only a version, only a phase, or both. For 3.1 and 3.3, the version contains the year
of the edition: `3.1-2007`, `3.1-2009`, `3.3-2021` and `3.3-2023`.

It never makes anything up. If the new phase requires more, such as the client of an order,
you have to add it, and you should also update `document.creation`. Texts that are too
long for an older version are not shortened either.

## From the tender to the order

A bid (84) contains prices, but hardly any descriptions. For the order, the client
therefore needs both the tender and the bid:

```python
# The bidder turns the tender into a bid and adds the prices.
bid, losses = gaeb.convert(tender, phase="84")


def add_price(item: gaeb.Item) -> gaeb.Item:
    return item.__replace__(price=gaeb.Price(unit=prices[item.id]))


bid = gaeb.edit(bid, gaeb.Item, add_price)

# The client copies the prices into the tender and turns it into the order.
priced_tender = gaeb.take_over_bid(tender, bid)
order, losses = gaeb.convert(priced_tender, phase="86")
```

`take_over_bid` copies everything the bidder may fill in, for example prices, products
and text complements. The rest stays as in the tender. It raises a `gaeb.Error` if the
bid belongs to another tender.

The same steps lead from the request for bids on a time contract (83Z) through the bid
(84Z) to the award (86ZR). There the client gives the prices, and the bidder sets the
`markup` of an item or category, in percent and negative for a markdown.

An individual order (86ZE) refers to the items of the time contract and contains the
ordered quantities. `convert` turns the ordinal number of each item into the reference,
`description.catalogue_number`, which stays the same when you renumber the order. You
remove the items that are not ordered and add the quantities.

## Work on a bid over several days

After `convert`, a bid no longer contains the short texts of the tender. If the bidder
wants to see them while working on the prices, change only the phase and convert at the
end:

```python
work = gaeb.from_xml(tender_xml).__replace__(phase="84")
work = gaeb.edit(work, gaeb.Item, add_price)
draft = gaeb.to_xml(work)  # save the draft and continue later

open_items = [
    item
    for item in gaeb.find_all(work, gaeb.Item)
    if item.price is None and item.flags.not_offered is None
]

# When everything is filled in, remove what a bid must not contain.
bid, losses = gaeb.convert(work, phase="84")
```

## Python details

### Types

| Rust | Python |
| --- | --- |
| struct | immutable class; the constructor takes keyword arguments |
| enum with content, e.g. `Entry` | one class per variant, e.g. `Entry.Item(item)` |
| value list, e.g. `YesNo`, `Phase` | `str` with the text used in the XML, e.g. `"Yes"`, `"83"` |
| `Version` | `str`, e.g. `"3.2"`, `"3.3-2021"` |
| number, date (`String`) | `str` as in the file, e.g. `"12.50"`, because a file may contain something else |
| `Vec`, array | `tuple` |
| `Amount` | `Decimal` |
| `Error` | `gaeb.Error`, a `ValueError` |

The fields `class` and `from` are called `class_` and `from_`, because both names are
keywords in Python.

The documentation of a field names the texts of its value list. Most lists accept other
texts too, because a file may contain them.

The content of a variant is its `value`, and `match` tells the variants apart:

```python
for entry in document.bill_of_quantities.content.value:
    match entry:
        case gaeb.Entry.Category(category):
            print(category.number, category.totals.total_net)
        case gaeb.Entry.Item(gaeb.Item(price=None) as item):
            print(item.number, "has no price")
```

Objects can be pickled, for example to send them to another process. A document keeps its
amounts, but a part on its own loses them.

### Performance

Reading a field copies its value. In a loop, store large values such as
`document.bill_of_quantities` in a variable first.

Reading, writing and converting release the GIL, so other threads can run in the
meantime. In `asyncio`, use a thread to avoid blocking the event loop:

```python
document = await asyncio.to_thread(gaeb.from_xml, xml)
```

## Rust

The functions are methods of `Document` with the same names, and `calculate` updates the
amounts after you assigned to a field directly. Documents are mutable, and a method that
fails leaves the document as it was:

```rust
use bimrails_gaeb::model::Project;
use bimrails_gaeb::{Document, Error, Loss, Phase};

fn order(tender: &mut Document, bid: &Document) -> Result<Vec<Loss>, Error> {
    tender.take_over_bid(bid)?;
    tender.edit(|project: &mut Project| project.name = Some("New building".to_owned()));
    tender.convert(None, Some(Phase::ContractAward))
}
```

For the full Rust documentation, run `cargo doc --open -p bimrails-gaeb` in the
repository.
