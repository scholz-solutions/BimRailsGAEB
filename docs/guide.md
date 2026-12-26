# User guide

The examples are in Python. The last section describes the [Rust API](#rust), which has
the same functions.

- [Read, change and write a file](#read-change-and-write-a-file)
- [Find and edit values](#find-and-edit-values)
- [Walk through a bill](#walk-through-a-bill)
- [Amounts](#amounts)
- [Create a new bill](#create-a-new-bill)
- [Change the structure of a bill](#change-the-structure-of-a-bill)
- [See what is missing or wrong](#see-what-is-missing-or-wrong)
- [Convert to another version or phase](#convert-to-another-version-or-phase)
- [From the tender to the order](#from-the-tender-to-the-order)
- [Time contracts](#time-contracts)
- [Invoices](#invoices)
- [Measured quantities](#measured-quantities)
- [Costs of a project](#costs-of-a-project)
- [Calculation of the prices](#calculation-of-the-prices)
- [Orders in the trade](#orders-in-the-trade)
- [Python details](#python-details)
- [Rust](#rust)

## Read, change and write a file

`from_xml` turns the bytes of a file into a `Document`, and `to_xml` turns it back into
XML:

```python
from datetime import date
from pathlib import Path

import bimrails_gaeb as gaeb

document = gaeb.from_xml(Path("estimate.x82").read_bytes())
creation = gaeb.Creation(date=date.today().isoformat(), software="My program")
document = document.__replace__(creation=creation)
Path("copy.x82").write_bytes(gaeb.to_xml(document))
```

GAEB requires `creation` to name the program that writes the file, not the one that wrote
the file you read. `convert` removes the old names; you have to set the new ones.

All objects are immutable. `__replace__` returns a copy with other values; from
Python 3.13 on, you can write `copy.replace(document, creation=creation)` instead.

Read the file as bytes, not as text: `from_xml` finds out the encoding. It accepts small
errors in the XML, such as control characters or a `&` that is not escaped. It raises a
`gaeb.Error` if the file is truncated, or if its version or phase is missing or unknown.
The older formats GAEB 90 and GAEB 2000 are not XML and not supported.

Elements and attributes that are not part of GAEB DA XML, such as those of a vendor, are
dropped on reading and therefore missing when you write the document.

You can save a document that is still incomplete, or that contains more than its phase
allows, and read it again later. [`notices`](#see-what-is-missing-or-wrong) tells you what is
missing or wrong.

## Find and edit values

`find_all` returns all values of a class, wherever they are in the document:

```python
provisional_items = [
    item
    for item in gaeb.find_all(document, gaeb.Item)
    if item.flags.provisional is not None
]
```

`edit` replaces them:

```python
def remove_discount(price: gaeb.Price) -> gaeb.Price:
    return price.__replace__(discount_percent=None)


document = gaeb.edit(document, gaeb.Price, remove_discount)
```

Both also take a part of a document, such as a category or a single item. This example
fills in one text complement (Textergänzung) of one item:

```python
answer = gaeb.Text.from_str("Muster AG")


def fill_in(complement: gaeb.TextComplement) -> gaeb.TextComplement:
    if complement.mark != "1":
        return complement
    return complement.__replace__(body=answer, empty=None)


def complete(item: gaeb.Item) -> gaeb.Item:
    return gaeb.edit(item, gaeb.TextComplement, fill_in) if item.id == item_id else item


document = gaeb.edit(document, gaeb.Item, complete)
```

`Text.from_str` makes a text without formatting, in which each `\n` begins a new line.

Quantities, prices, percentages and dates are `str`, exactly as in the file, because a
file may contain something else than a number. Use `Decimal` to calculate with them.

## Walk through a bill

This example prints the full ordinal number (Ordnungszahl) and the short text of each item:

```python
for item in gaeb.find_all(document, gaeb.Item):
    text = item.description and item.description.outline
    print(item.full_number, text or "")  # e.g. "01.02.0010 Concrete wall"
```

`number` is only the part of the item itself, such as `0010`. Use `full_number` to match
the items of two files or of a price list, because the `id` can be different in every file.

`str` turns a text into readable lines: one for each paragraph, list item and table row,
with tabs between the cells. It leaves out images and formatting. To keep them, go through
`text.content`.

A bill is a tree. Its categories, such as lots and titles, contain other categories or
items:

```python
for entry in document.bill_of_quantities.content.value:
    match entry:
        case gaeb.Entry.Category(category):
            print(category.full_number, category.title or "", category.totals.total_net)
        case gaeb.Entry.Item(item):
            print(item.full_number, item.total)
```

An `Entry` can also be a `MarkupItem` (Zuschlagsposition), a `Remark` or a
`PerformanceDescription`. Bills for master agreements also have the entries `Hourly` and
`Material`, which contain an `Item`, and `ClientMarkup` and `ContractorMarkup`, which
contain a `MarkupItem`. `find_all` returns these items together with all others.

## Amounts

Totals are always calculated, never entered. This also applies to totals in a file you
read. If the sender calculated something else,
[a notice of the kind `deviating`](#see-what-is-missing-or-wrong) shows both values.

```python
totals = document.bill_of_quantities.totals
print(totals.total_net, totals.vat_amount, totals.total_gross)
```

Amounts are of the type `Decimal`. An amount is `None` if it cannot be calculated, for
example because a price is not a number.

| Amount | Calculation |
| --- | --- |
| Item | quantity × unit price, less the discount; in an invoice, the billed quantity |
| Markup item | percentage of the items it applies to, less the discount |
| Category, lot group, bill | sum of the content, less the discount, or the agreed lump sum |
| VAT | percentage of the net total for each VAT rate |

Every result is rounded to the cent, with half a cent rounded away from zero. VAT is
rounded once per rate and not per item.

Alternatives and provisional items without total count only if they are awarded. The base
item then no longer counts. Dropped items do not count either. In an order (86) and its
confirmation (87), items of a change order (Nachtrag) count only with the status `Approved`,
because the client orders nothing else. Before that, only those with the status `Withdrawn`,
`Rejected` or `ObjToRecj` (objection to the rejection) do not count. In an
[invoice](#invoices), everything that is billed counts. An item without a quantity or a
price has no amount and is missing from the totals. Only a lump sum needs no quantity.

Amounts and full numbers exist only in a document. An item or another part that you create
or change has none until you put it into a document.

There are no sums by catalogue, for example by cost group of DIN 276. If you add up the
items by their `catalogue_assignments`, note that the quantity of an item can be divided
between several cost groups (`quantity_splits`).

## Create a new bill

`breakdown` defines the levels of the ordinal numbers. `renumber` needs it to number the
categories and items:

```python
def describe(outline: str, detail: str) -> gaeb.Description:
    texts = (gaeb.TextNode.Text(gaeb.Text.from_str(it)) for it in (outline, detail))
    short, long = (gaeb.Text(content=(text,)) for text in texts)
    return gaeb.Description(outline=short, detail=long)


bill = gaeb.BillOfQuantities(
    id="bill",
    name="2026-17",
    title="Extension of the school",
    date=creation.date,
    text_completeness="AllTxt",
    breakdown=(
        gaeb.Breakdown(kind="BoQLevel", length="2", numeric="Yes"),
        gaeb.Breakdown(kind="Item", length="4", numeric="Yes"),
    ),
)
estimate = gaeb.Document(
    version="3.3-2021", phase="82", creation=creation, bill_of_quantities=bill
)

wall = gaeb.Item(
    quantity="12.5",
    unit="m2",
    price=gaeb.Price(unit="150"),
    description=describe("Concrete wall", "Wall of concrete C25/30, 20 cm thick"),
)
concrete_works = gaeb.Category(
    title=gaeb.Text.from_str("Concrete works"),
    content=gaeb.Content.Items((gaeb.Entry.Item(wall),)),
)
estimate = gaeb.insert_entry(estimate, gaeb.Entry.Category(concrete_works))
estimate = gaeb.renumber(estimate, step=10)
```

Insert a category together with all its items. Every call of `insert_entry` copies the
document and calculates it again, which takes long if you insert thousands of single items.

The outline and detail text of an item can consist of several parts, for example a text and a
`TextComplement`. That is why their text is inside a `TextNode.Text`.

## Change the structure of a bill

Entries are addressed by their identifier (`id`), not by their number. An inserted entry
gets a new one if it has none or if the document already uses it, for example because the
entry is a copy. If you choose one, it has to start with a letter or an underscore:

```python
new_item = wall.__replace__(id="new-1", quantity="3")

document = gaeb.move_entry(document, item_id, into=category_id)
document = gaeb.insert_entry(document, gaeb.Entry.Item(new_item), before=item_id)
document = gaeb.remove_entry(document, other_id)
document = gaeb.renumber(document, step=10)
```

These functions work on `document.bill_of_quantities`, not on the bills in a cost
determination. Without `before` or `into`, an entry goes to the end of the top level.
Moving and inserting do not change any numbers. If two entries then have the same full
number, `notices` reports both, because bid, order and invoice find an item by its number.
`renumber` assigns new ones to all categories and items.

`remove_entry` also removes the references to the entry, for example those of a lot group
or a markup item. If another item takes its text from the removed one (`text_source`), that
reference stays, and you have to give the item a text of its own.

Renumber only before you send the bill to anyone. GAEB requires the numbers of a tender
to stay the same in the bid, and those of an order up to the invoice.

For a change order (Nachtrag), insert the items into the order with a free `number` of your
own and `change_order=gaeb.ChangeOrderMark(number="1", status="Approved")`. If the
contractor offers the prices in a bid (84), combine it with the tender (83) for the change
order, as described [below](#from-the-tender-to-the-order), and insert the items of the
result. An unrequested offer (85) already contains the texts of its new items, so you can
insert them directly.

An entry from another bill keeps its `catalogue_assignments`. Check that these catalogues
mean the same in your bill.

## See what is missing or wrong

```python
for notice in gaeb.notices(document):
    print(notice)  # e.g. "contractor: missing"
```

`notices` compares the document with the rules of its version and phase. It only reads the
document: nothing is shortened, rounded or filled in, and `to_xml` writes the document with
or without notices. A `Notice` has these attributes:

| Attribute | Content |
| --- | --- |
| `path` | the field, e.g. `bill_of_quantities.content[0].unit`; indices start at 0 |
| `id` | the identifier of the item, category or other part that contains the field, if any |
| `kind` | see below |
| `text` | what is wrong, e.g. `longer than 20 characters` |

| Kind | Meaning |
| --- | --- |
| `missing` | The version and phase require the field. |
| `too long` | The text or number is longer than allowed. |
| `malformed` | The value is not written as it has to be, e.g. `1,5` instead of `1.5`, or a number is out of range. |
| `not allowed` | The version and phase do not allow the value here, and `convert` can leave it out. Or it has to be unique, as an identifier or full ordinal number. |
| `unanswered` | A bid (84) lacks an answer of the bidder: a price, the percentage of a markup item, a requested quantity or a text complement. The file is valid without it. |
| `deviating` | The file states another result than the library has calculated, e.g. `999.00 in the file, but 50.00 calculated` for the total of an item. The document contains the calculated one. The notice disappears when this result changes. |

If there are no notices or only those of the kinds `unanswered` and `deviating`, the file is valid by the
official GAEB schema. The schema does not check that every ordinal number is unique, although
GAEB requires it, so `notices` goes further here.

In an editor, call `notices` after every change and group the result by `id`, to show each
notice next to its item.

## Convert to another version or phase

```python
document, changes = gaeb.convert(document, version="3.2", phase="83")
for change in changes:
    print(change)  # e.g. "project.id: left out"
```

`convert` leaves out or replaces what the target does not allow and lists it in `changes`.
These are notices too, of the kind `left out` or `replaced`. A replaced value has the new one
in `replacement`, and `path` is the place in the old document. Content that the target only
writes in another way is not listed, for example a list in the long text of a time contract,
which becomes paragraphs without numbers.

The names of the programs that wrote the old file are left out too. An item or category that
is marked as dropped is left out as a whole if the target does not have this mark. Only a
bid (84) keeps it, because it has the same items as the tender.

You can give only a version, only a phase, or both. In 3.1 and 3.3, the year of the edition
is part of the name:

| Version | Phases |
| --- | --- |
| `3.1-2007` | 81 to 86, 93, 94, 96, 97 |
| `3.1-2009` | 81 to 87 |
| `3.2` | all except 50, 51 and 89B |
| `3.3-2021`, `3.4` | all |
| `3.3-2023` | only 31 |

`convert` never makes anything up. If the new phase requires more, such as the client of
an order, you have to add it. Texts that are too long for an older version are not
shortened either. `notices` lists both for the new document.

## From the tender to the order

The bidder enters the prices in the tender (83) and turns it into a bid (84):

```python
def add_price(item: gaeb.Item) -> gaeb.Item:
    price = prices.get(item.full_number)
    return item.__replace__(price=gaeb.Price(unit=price)) if price else item


work = gaeb.edit(tender, gaeb.Item, add_price)
draft = gaeb.to_xml(work)  # save the draft and continue later

bid, changes = gaeb.convert(work, phase="84")
to_do = gaeb.notices(bid)

address = gaeb.Address(
    name="Muster AG", street="Hauptstr. 1", postal_code="10115", city="Berlin"
)
bid = bid.__replace__(contractor=gaeb.ContractParty(address=address), creation=creation)
Path("bid.x84").write_bytes(gaeb.to_xml(bid))
```

In a markup item, the bidder fills in the percentage (`MarkupItem.markup`) instead of a
price. The VAT rate goes into `bill_of_quantities.totals.vat_percent`; without it, there is
no gross total. Items that the bidder does not offer (`flags.not_offered`) need no price,
and 0 is a price.

`to_do` lists what the bidder still has to answer and what the schema requires, here the
bidder's address. It does not list that `creation` still has the date of the tender and no
program. While prices are entered in an editor, show these notices of the bid and not those
of `work`: `work` is still a tender, in which every price is `not allowed`.

You can still change prices in `bid`, and its totals stay right. Its file, however, lacks
the texts and titles of the client and, since 3.2, the units. It does not say either which
items are alternatives or provisional, or what a markup item applies to. Items that do not
count have only a unit price in it and no total, as GAEB defines. `changes` lists everything
that `to_xml` will leave out. So save a draft of `work` and not of `bid`.

When you read a bid from its file, an item with a unit price but no total does not count.
The quantity of an item can be missing in the file. It is then calculated from the total and
the unit price.

For the order, the client needs both the tender and the bid:

```python
offer = gaeb.take_over_bid(tender, bid)
print(offer.bill_of_quantities.totals.total_net)

order, changes = gaeb.convert(offer, phase="86")
```

`take_over_bid` copies everything the bidder may fill in, for example prices, products
and text complements. The rest stays as in the tender. It raises a `gaeb.Error` if the
bid belongs to another tender. To compare several bids, combine each one with the tender and
not with your estimate, because items that a bid does not contain would keep your prices. An
item without a price is missing from the total, so look for such items first with
`gaeb.notices(bid)`.

If you award an alternative or a provisional item, mark it before you convert:
`alternative.awarded` becomes `"AltAccept"`, or `flags.provisional_awarded` becomes `"Yes"`.
If you order a change order, its items need the `change_order.status` `"Approved"`.

An alternative bid (Nebenangebot, 85) is not combined with the tender. It contains the
texts only of the items that are new or modified.

## Time contracts

In a request for bids on a time contract (Zeitvertrag, 83Z), the client gives the prices.
The bid (84Z) sets the `markup` of an item or category, in percent and negative for a
markdown. The steps up to the award (86ZR) are the same as [from the tender to the
order](#from-the-tender-to-the-order). In phases other than those of a time contract,
`convert` makes the markup part of the discount: a markup of 20 % is a discount of -20 %.
If the bidder sets one markup for a whole category, its items need the markup `"0"`.

An individual order (86ZE) refers to the items of the time contract and contains the
ordered quantities, but no prices. Mark everything else as dropped, so that `convert` leaves
it out:

```python
def call_off(item: gaeb.Item) -> gaeb.Item:
    if quantity := ordered.get(item.full_number):
        return item.__replace__(quantity=quantity)
    return item.__replace__(flags=item.flags.__replace__(not_applicable="Yes"))


call, changes = gaeb.convert(gaeb.edit(award, gaeb.Item, call_off), phase="86ZE")
```

Categories without an ordered item stay, unless you set their `not_applicable` too. `convert`
turns the ordinal number of each item into the reference to the time contract,
`description.catalogue_number`, which stays the same when you renumber the order.

With this reference, the invoice gets the prices and texts from the award (86ZR):

```python
contract, _ = gaeb.convert(award, phase="89")
rates = {item.full_number: item for item in gaeb.find_all(contract, gaeb.Item)}


def add_rate(item: gaeb.Item) -> gaeb.Item:
    rate = rates[item.description.catalogue_number]
    return rate.__replace__(
        id=item.id, number=item.number, billed_quantity=item.quantity
    )


call_invoice, changes = gaeb.convert(gaeb.edit(call, gaeb.Item, add_rate), phase="89")
```

The titles of the categories are missing in an individual order, so you have to set them
again. Each item is rounded after the markup. The total can therefore differ by some cents
from a calculation that applies the markup to a whole sum.

## Invoices

An invoice (Rechnung, phase 89) contains the bill of quantities with the billed quantities
and an `Invoice` with the rest. Phase 89B supplements an electronic invoice of another
format, such as XRechnung. It has the same bill, but only the number of that invoice, the
issuer and the period of the work:

```python
def bill(item: gaeb.Item) -> gaeb.Item:
    return item.__replace__(billed_quantity=measured.get(item.full_number, "0"))


invoice, changes = gaeb.convert(gaeb.edit(order, gaeb.Item, bill), phase="89")
invoice = invoice.__replace__(
    invoice=gaeb.Invoice(number="2026-17", kind="final account")
)
print(invoice.bill_of_quantities.totals.total_net)
```

Only the billed quantity counts. An item without it has no amount, even if it is a lump sum.
Every item that has one counts, also alternatives and provisional items, because an invoice
contains only work that was done.

The `kind` of an interim invoice (Abschlagsrechnung) is `"deduction"`. `settlement` says
whether the billed quantities contain all work so far (`"accumulated"`) or only that of the
period (`"periodic"`).

If the order has a discount that is an amount, `convert` turns it into a percentage, so that
a partial invoice contains only a part of it. An agreed `lump_sum` stays; remove it if the
invoice is only for a part of the work.

You have to fill in the total of the invoice and the `shares` that lead to it, such as
retentions and earlier payments. The client defines how they are calculated. In the simplest
case they are the totals of the bill:

```python
totals = invoice.bill_of_quantities.totals
shares = [
    gaeb.InvoiceShare(
        kind="basic amount", name="Net total", amount=str(totals.total_net)
    ),
    gaeb.InvoiceShare(kind="VAT", name="VAT", amount=str(totals.vat_amount)),
]
details = invoice.invoice.__replace__(
    shares=shares, total_gross=str(totals.total_gross)
)
invoice = invoice.__replace__(invoice=details)
to_do = gaeb.notices(invoice)
```

`to_do` lists the other fields that an invoice needs, such as the issuer with the tax number.

The next interim invoice is made from the order again. In `previous_invoices`, it repeats the
number, date and kind of each earlier invoice, and `total_net` and `vat_amount` from the
totals of its bill.

## Measured quantities

A quantity determination (Mengenermittlung) shows how much of each item was built and how
this was measured. It is a file of its own (phase 31) or part of a bill of quantities.
Each item has rows that contain a small calculation, for example length × width of a wall.

GAEB prescribes the format of these rows: 80 characters in fixed columns, defined by the
rules [REB 23.003](https://www.bast.de/DE/Publikationen/Regelwerke/Verkehrstechnik/V-REB-VB/REB-VB-Inhalt.html)
for electronic construction billing (Regelungen für die elektronische Bauabrechnung). The
library calculates the quantity from them instead of taking it from the file:

```python
measured = {
    item.full_number: item.quantity_determination.quantity
    for item in gaeb.find_all(document, gaeb.Item)
    if item.quantity_determination is not None
}
```

This quantity does not change the `quantity` or `billed_quantity` of the item, and
therefore no amount either. The example for [invoices](#invoices) bills it.

The number of the formula for a free expression is 91. Such a row ends with `=` and has an
address, by which other rows can refer to it:

```python
def row(expression: str, address: str) -> str:
    return f"{'':29}91{expression:<38}{address:<11}"


line = gaeb.QuantityDeterminationLine(takeoff=row("2.5*3.0=", "0001A0"))
```

The calculated quantity has three decimals. It is `None` if a row does not follow the
rules, for example because it refers to a row that does not exist or contains `3 * -4`
instead of `3 * (-4)`. A written file then contains no quantity for this item. If no row
contains a calculation, the library keeps the quantity from the file or the one you set.

The library uses the edition of 2009, which rounds only the result. A file can also name
the edition of 1979. Other programs may round every row of it, so that the last decimal
differs.

The rows can refer to rows of other items. Attached files, such as photos and drawings,
are in `document.bill_of_quantities.attachments`.

For each interim invoice, some contractors send only the new rows (phase 31). These can refer
to rows of the earlier files. So put the rows of all files together before you read the
quantities:

```python
rows = defaultdict(list)
for file in files:  # the documents, oldest first
    for item in gaeb.find_all(file, gaeb.Item):
        if item.quantity_determination is not None:
            rows[item.full_number] += item.quantity_determination.lines


def with_all_rows(item: gaeb.Item) -> gaeb.Item:
    lines = rows[item.full_number]
    takeoff = gaeb.QuantityDetermination(lines=lines) if lines else None
    return item.__replace__(quantity_determination=takeoff)


everything = gaeb.edit(order, gaeb.Item, with_all_rows)
```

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
| Element | quantity × unit price, or else the sum of the elements in it, plus the markup |
| Section, cost determination | sum of the content, less the discount, or the agreed lump sum |
| Item that a reference changes (`CostReference.item`) | the values of the reference, and those of the item for the rest |
| Property | result of its formula, e.g. `2.5*(3+4)` |

If there is nothing to calculate an element from, or a property has no formula that can be
calculated, the library keeps the total or value that is in the file or that you set.

GAEB does not define how the unit price of an element follows from its references and
their share in percent. The library therefore leaves both as they are.

GAEB has two ways to write the numbers. In 50.1 and 51.1, every level has only its own
part (`number`); in 50.2 and 51.2, it has the full number (`full_number`), such as
`133.0.1`. `convert` changes one into the other. If a cost determination has a single bill
of quantities, `convert` also turns it into a file with this bill, and back.
A full number that does not start with the one above it, such as 310 below 300, cannot be
restored from 50.1 and 51.1: it comes back as `300.310`. `changes` contains it.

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
quotation, changes = gaeb.convert(quotation, phase="94")
```

Keep the `id` and the `references` of the articles: with them, the other side finds the
items of its own file and of its bill of quantities.

The library calculates no totals of an order, because GAEB does not define whether a net
price is for one unit or for the whole item. The
[domain documentation](gaeb-schema/processes/trade.md#prices) explains this. `convert`
does not turn a bill of quantities into an order either.

## Python details

### Types

The [model](model/README.md) and the [glossary](gaeb-schema/README.md#glossary) use the
names of Rust. This is what they are in Python:

| Rust | Python |
| --- | --- |
| struct | immutable class; the constructor takes keyword arguments |
| enum with content, e.g. `Entry` | one class per variant, e.g. `Entry.Item`, with the content in `value` |
| value list, e.g. `YesNo`, `Phase` | `str` with the text used in the XML, e.g. `"Yes"`, `"83"` |
| `Version` | `str`, e.g. `"3.2"`, `"3.3-2021"` |
| `String` | `str` |
| `Vec`, array | `tuple` |
| `Amount` | `Decimal` |
| `Display` of `Text` | `str(text)` |
| `Error` | `gaeb.Error`, a `ValueError` |

The field `class` is called `class_`, because `class` is a keyword in Python.

The documentation of a field names the texts of its value list. Most lists accept other
texts too, because a file may contain them.

Documents and their parts can be pickled, for example to send them to another process. A
document keeps its amounts, but a part on its own loses them. A bid (84) that was read from
a file loses the sums that its markup items apply to, and its totals become `None`: send
its XML instead. A `Notice` cannot be pickled; send `str(notice)` instead.

### Performance

Reading a field copies its value. In a loop, store large values such as
`document.bill_of_quantities` in a variable.

Reading, writing, converting and `notices` release the GIL, so other threads can run in the
meantime. In `asyncio`, use a thread to avoid blocking the event loop:

```python
document = await asyncio.to_thread(gaeb.from_xml, xml)
```

## Rust

The functions are methods of `Document`. Documents are mutable, and a method that fails
leaves the document as it was:

```rust
use std::error::Error;
use std::fs;

use bimrails_gaeb::model::Price;
use bimrails_gaeb::{Document, Version};

fn main() -> Result<(), Box<dyn Error>> {
    let mut document = Document::from_xml(fs::read("estimate.x82")?)?;
    document.edit(|price: &mut Price| price.discount_percent = None);
    for change in document.convert(Some(Version::V3_2), None)? {
        println!("{change}");
    }
    for notice in document.notices() {
        println!("{notice}");
    }
    fs::write("copy.x82", document.to_xml()?)?;
    Ok(())
}
```

After you have assigned to a field directly, call `calculate` to update the amounts, also
before you call `notices`.

The free functions `edit` and `find_all` do the same as the methods for a part of a document.
A changed part has no amounts until you call `calculate`.

For the full Rust documentation, run `cargo doc --open -p bimrails-gaeb` in the
repository.
