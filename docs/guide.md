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
- [Versions and kinds of documents](#versions-and-kinds-of-documents)
- [The documents of a work package](#the-documents-of-a-work-package)
- [From the tender to the order](#from-the-tender-to-the-order)
- [Change orders](#change-orders)
- [Time contracts](#time-contracts)
- [Measured quantities](#measured-quantities)
- [Invoices](#invoices)
- [Costs of a project](#costs-of-a-project)
- [Calculation of the prices](#calculation-of-the-prices)
- [Orders in the trade](#orders-in-the-trade)
- [Python details](#python-details)
- [Rust](#rust)

## Read, change and write a file

`Document.from_xml` turns the bytes of a file into a `Document`, and `to_xml` turns it back
into XML:

```python
from datetime import date
from pathlib import Path

import bimrails_gaeb as gaeb

document = gaeb.Document.from_xml(Path("estimate.x82").read_bytes())
creation = gaeb.Creation(date=date.today().isoformat(), software="My program")
document = document.__replace__(creation=creation)
Path("copy.x82").write_bytes(document.to_xml())
```

GAEB requires `creation` to name the program that writes the file, not the one that wrote
the file you read. A document that is converted to another version or created from another one
loses the old names; you have to set the new ones.

All objects are immutable. `__replace__` returns a copy with other values; from
Python 3.13 on, you can write `copy.replace(document, creation=creation)` instead.

Read the file as bytes, not as text: `from_xml` finds out the encoding. It accepts small
errors in the XML, such as control characters or a `&` that is not escaped. It raises a
`gaeb.Error` if the file is truncated, or if its version or kind is missing or unknown.
The older formats GAEB 90 and GAEB 2000 are not XML and not supported.

Elements and attributes that are not part of GAEB DA XML, such as those of a vendor, are
dropped on reading and therefore missing when you write the document.

You can save a document that is still incomplete, or that contains more than its kind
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
item then no longer counts. Dropped items (`flags.not_applicable`) do not count either. An
item without a quantity or a price has no amount and is missing from the totals. Only a lump
sum needs no quantity.

An item can belong to a change order (Nachtrag), whose status is `change_order.status`. If the
item has none, the status of its category or bill applies. In an order and its confirmation,
it counts only with the status `Approved`, because the client orders nothing else. Before
that, only the statuses `Withdrawn`, `Rejected` and `ObjToRecj` (objection to the rejection)
do not count. Without any status, it counts like other items, and `notices` reports it. In an
[invoice](#invoices), everything that is billed counts.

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
    version="3.3-2021", kind="cost estimate", creation=creation, bill_of_quantities=bill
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
estimate = estimate.insert_entry(gaeb.Entry.Category(concrete_works))
estimate = estimate.renumber(step=10)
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

document = document.move_entry(item_id, into=category_id)
document = document.insert_entry(gaeb.Entry.Item(new_item), before=item_id)
document = document.remove_entry(other_id)
document = document.renumber(step=10)
```

These methods work on `document.bill_of_quantities`, not on the bills in a cost
determination. Without `before` or `into`, an entry goes to the end of the top level.
Moving and inserting do not change any numbers. If two entries then have the same full
number, `notices` reports both, because bid, order and invoice find an item by its number.
`renumber` assigns new ones to all categories and items.

`remove_entry` also removes the references to the entry, for example those of a lot group
or a markup item. If another item takes its text from the removed one (`text_source`), that
reference stays, and you have to give the item a text of its own.

Renumber only before you send the bill to anyone. GAEB requires the numbers of a tender
to stay the same in the bid, and those of an order up to the invoice.

An entry from another bill keeps its `catalogue_assignments`. Check that these catalogues
mean the same in your bill.

## See what is missing or wrong

```python
for notice in document.notices():
    print(notice)  # e.g. "contractor: missing"
```

`notices` compares the document with the rules of its version and kind. It only reads the
document: nothing is shortened, rounded or filled in, and `to_xml` writes the document with
or without notices. A `Notice` has these attributes:

| Attribute | Content |
| --- | --- |
| `path` | the field, e.g. `bill_of_quantities.content[0].unit`; indices start at 0 |
| `id` | the identifier of the item, category or other part that contains the field, if any |
| `kind` | see below |
| `text` | what is wrong, e.g. `longer than 20 characters` |
| `replacement` | only from [`convert`](#versions-and-kinds-of-documents) and `create_…`: the new value, if there is one |

| Kind | Meaning |
| --- | --- |
| `missing` | The version and kind require the field. |
| `too long` | The text or number is longer than allowed. |
| `malformed` | The value is not written as it has to be, e.g. `1,5` instead of `1.5`, or a number is out of range. |
| `not allowed` | The version and kind do not allow the value here, and `convert` can leave it out. Or it has to be unique, as an identifier or full ordinal number. |
| `unanswered` | A bid lacks an answer of the bidder: a price, the percentage of a markup item, a requested quantity or a text complement. The file is valid without it. |
| `deviating` | The file states another result than the library has calculated, e.g. `999.00 in the file, but 50.00 calculated` for the total of an item. The document contains the calculated one. The notice disappears when this result changes. |

If there are no notices or only those of the kinds `unanswered` and `deviating`, the file is
valid by the official GAEB schema. The schema does not check that every ordinal number is unique, although
GAEB requires it, so `notices` goes further here.

In an editor, call `notices` after every change and group the result by `id`, to show each
notice next to its item.

## Versions and kinds of documents

`document.version` and `document.kind` say what a document is. GAEB calls the kind the
exchange phase (Austauschphase) and gives it a number, which is also in the file name, such as
`bid.x84`. The library uses names instead:

| Kind | German | Number | Versions |
| --- | --- | --- | --- |
| `quantity determination` | Mengenermittlung | 31 | since 3.2 |
| `cost catalogue` | Baukostenkatalog | 50.1, 50.2 | since 3.3 |
| `cost determination` | Kostenermittlung | 51.1, 51.2 | since 3.3 |
| `calculation` | Kalkulationsdaten | 52 | since 3.2 |
| `catalogue` | Universelle LV-Daten | 80 | since 3.2 |
| `specification` | Leistungsbeschreibung | 81 | all |
| `cost estimate` | Kostenanschlag | 82 | all |
| `tender` | Angebotsaufforderung | 83 | all |
| `bid` | Angebotsabgabe | 84 | all |
| `alternative bid` | Nebenangebot | 85 | all |
| `order` | Auftragserteilung | 86 | all |
| `order confirmation` | Auftragsbestätigung | 87 | since 3.1-2009 |
| `time contract tender` | Zeitvertrag, Angebotsaufforderung | 83Z | since 3.2 |
| `time contract bid` | Zeitvertrag, Angebotsabgabe | 84Z | since 3.2 |
| `time contract` | Zeitvertrag, Rahmenauftrag | 86ZR | since 3.2 |
| `call order` | Zeitvertrag, Einzelauftrag | 86ZE | since 3.2 |
| `invoice` | Rechnung | 89 | since 3.2 |
| `invoice supplement` | Rechnungsbegründende Unterlage | 89B | since 3.3 |
| `price inquiry` | Handel, Preisanfrage | 93 | all except 3.1-2009 |
| `quotation` | Handel, Preisangebot | 94 | all except 3.1-2009 |
| `purchase order` | Handel, Bestellung | 96 | all except 3.1-2009 |
| `purchase order confirmation` | Handel, Auftragsbestätigung | 97 | all except 3.1-2009 |

The versions are `3.1-2007`, `3.1-2009`, `3.2`, `3.3-2021`, `3.3-2023` and `3.4`. In 3.1 and
3.3, the year of the edition is part of the name. The edition `3.3-2023` contains only the
quantity determination.

`convert` changes the version, for example because the recipient's program does not know the
new one:

```python
document, changes = document.convert("3.2")
for change in changes:
    print(change)  # e.g. "project.id: left out"
```

It leaves out or replaces what the version does not allow and lists it in `changes`. These are
notices too, of the kind `left out` or `replaced`, and `path` is the place in the old document.
Content that the version only writes in another way is not listed, for example a list inside
a list item, which stands behind the item in 3.1.

Nothing is made up. If the version requires more, you have to add it. Texts that are too long
for an older version are not shortened either. `notices` lists both for the new document.

The kind does not change: a tender stays a tender. A document of another kind is a new
document, and the next section describes how to make one.

## The documents of a work package

A work package (Vergabeeinheit) is the part of the construction work that is awarded with one
bill of quantities, such as the carpentry. Several documents about it are created over time.
Each has one author and one recipient, and each answers an earlier one: the bid answers the
tender, and the invoice the order. None of them replaces the other, so your program keeps them
all.

A `WorkPackage` holds these documents and makes the next one. You name the document that you
answer, and the package looks up what else is needed:

```python
package = gaeb.WorkPackage([tender])
package.add(bid)
package.add(other_bid)

order, changes = package.create_order(bid)
order = order.__replace__(client=client, creation=creation)
package.add(order)
```

Here the package looks up the tender, because a bid has prices but no texts. It finds the items
by their ordinal number.

There is one method for each kind of document, such as `create_tender`, `create_bid` or
`create_invoice`. They have in common:

- The result is a draft. It is not in the package until you `add` it, so you can complete it
  first. The document that it is made from does not change.
- `changes` lists what the new kind does not allow, as with `convert`: the tender loses the
  prices of the cost estimate. An item or category that is marked as dropped is left out as a
  whole if the kind does not have this mark.
- Nothing is made up. The order in the example does not contain the client, because neither
  the tender nor the bid named one. `order.notices()` lists it as missing.
- `version` creates the document in another version, e.g. `create_order(bid, version="3.4")`.

Which documents belong to a package is your decision. The library does not check it. You only get
a `gaeb.Error` if a document answers an item that the other one does not contain. Where
several documents of a kind are possible, the one that you added last counts. The package only
exists in memory. Store the files as you like, and put the documents into a new `WorkPackage`
when you need it.

Each party has packages of its own, with the documents that it has sent or received. The bidder's
package can contain a calculation or the quotation of a supplier, which the client never sees.
The [example project](../examples/family_house/README.md#who-has-which-documents) shows this with
twelve parties.

A document can be in several packages. They share it, so this takes nearly no memory.

## From the tender to the order

The client turns a cost estimate into a tender, which has no prices:

```python
tender, changes = gaeb.WorkPackage().create_tender(estimate)
```

The bidder makes a bid from the tender and enters the prices:

```python
bid, changes = gaeb.WorkPackage().create_bid(tender)


def add_price(item: gaeb.Item) -> gaeb.Item:
    price = prices.get(item.full_number)
    return item.__replace__(price=gaeb.Price(unit=price)) if price else item


bid = gaeb.edit(bid, gaeb.Item, add_price)

address = gaeb.Address(
    name="Muster AG", street="Hauptstr. 1", postal_code="10115", city="Berlin"
)
bid = bid.__replace__(contractor=gaeb.ContractParty(address=address), creation=creation)
to_do = bid.notices()
Path("bid.x84").write_bytes(bid.to_xml())
```

In a markup item, the bidder fills in the percentage (`MarkupItem.markup`) instead of a
price. The VAT rate goes into `bill_of_quantities.totals.vat_percent`; without it, there is
no gross total. Items that the bidder does not offer (`flags.not_offered`) need no price,
and 0 is a price. `to_do` lists what the bidder still has to answer.

While `bid` is in memory, it contains everything of the tender, and its totals are right. Its
file, however, lacks the texts and titles of the client and, since 3.2, the units. It does not
say either which items are alternatives or provisional, or what a markup item applies to. Items
that do not count have only a unit price in it and no total, as GAEB defines. `changes` lists
everything that `to_xml` will leave out.

To save an unfinished bid, enter the prices in a copy of the tender instead, whose file keeps
everything. `create_bid` takes the prices along when you are done.

When you read a bid from its file, an item with a unit price but no total does not count.
The quantity of an item can be missing in the file. It is then calculated from the total and
the unit price.

The client puts all bids into one package and compares them (Preisspiegel):

```python
package = gaeb.WorkPackage([estimate, tender, *bids])
comparison = package.compare_bids()
for offer in comparison.offers:
    print(offer.kind, offer.bidder, offer.total_net)
for item in comparison.items:
    print(item.full_number, item.outline, [it and it.unit for it in item.prices])
```

The first offer is your own cost estimate, if the package contains one. `prices` has the same
order as `offers`, and `None` where a price is missing. A total lacks these items, so look at
them before you compare the totals. Which items count comes from the tender, because a bid
does not say it.

`create_order(bid)` then combines the tender with everything that the bidder may fill in, for
example prices, products and text complements. If you award an alternative or a provisional
item, mark it in the order: `alternative.awarded` becomes `"AltAccept"`, or
`flags.provisional_awarded` becomes `"Yes"`.

`create_alternative_bid` makes an alternative bid (Nebenangebot) from the tender. The bidder
sets the `alternative_bid_status` of each item: `"Modified"`, `"New"`, `"N/A"` for one that is
dropped, or `"Identical"`. `create_order` takes modified and new items as a whole from the
alternative bid and treats identical ones as in a normal bid. An alternative bid is complete:
what is dropped or missing in it is not in the order.

## Change orders

A change order (Nachtrag) adds or changes work after the order. Its steps are the same as for
the order itself: a tender with only the additional items, a bid and an order. Its items have
ordinal numbers that are not used yet and a mark, which can also be on the category or bill:

```python
change = gaeb.ChangeOrderMark(number="1", status="Approved")
```

Add the order for the change to the package after the main order. Whenever you create a
quantity determination, a call order or an invoice from the main order, the package adds the
items of the later orders. An item with a number that already exists replaces the old one.
What has another status than `Approved` neither adds nor replaces anything. Pass the main
order as it is in the package, because the package does not know a changed copy, and then only
this copy counts.

Each order has its own VAT rate and discounts. If there are several orders, the items therefore
get the rate of their order, and a discount or lump sum of a bill or category becomes a
percentage of its items, in `price.discount_percent`. If this is not possible, for example
because the items have no prices, the agreed amount stays where it is.

If the contractor offers additional work that nobody has asked for, they send an alternative
bid, which already contains the texts of the new items.

## Time contracts

For a time contract (Zeitvertrag), the client gives the prices in the tender
(`create_time_contract_tender`). The bid sets the `markup` of an item or category, in percent
and negative for a markdown. `create_bid` and `create_order` work as [described
above](#from-the-tender-to-the-order), and the order is the time contract. In documents of
other kinds, the markup is part of the discount: a markup of 20 % is a discount of -20 %.
If the bidder sets one markup for a whole category, its items need the markup `"0"`.

A call order (Einzelauftrag) refers to the items of the time contract and contains the
ordered quantities, but no prices. Mark everything else as dropped in a copy of the contract,
so that it is left out:

```python
def call_off(item: gaeb.Item) -> gaeb.Item:
    if quantity := ordered.get(item.full_number):
        return item.__replace__(quantity=quantity)
    return item.__replace__(flags=item.flags.__replace__(not_applicable="Yes"))


work = gaeb.WorkPackage([contract])
call, changes = work.create_call_order(gaeb.edit(contract, gaeb.Item, call_off))
work.add(call)
```

Categories without an ordered item stay, unless you set their `not_applicable` too. The ordinal
number of each item becomes the reference to the time contract,
`description.catalogue_number`, which stays the same when you renumber the order.

Each call order has invoices of its own, so it gets a package of its own, together with the
time contract. [`create_invoice`](#invoices) then takes the parties, the prices with their
markups and discounts, the VAT rate and the texts from the contract. The titles of the
categories are missing in a call order, so you have to set them again. Each item is rounded
after the markup. The total can therefore differ by some cents from a calculation that applies
the markup to a whole sum.

## Measured quantities

A quantity determination (Mengenermittlung) shows how much of each item was built and how
this was measured. The planner can also create one from a specification, for the quantities that
follow from the drawings. It is a document of its own, but a bill of quantities can contain one too.
Each item has rows that contain a small calculation, for example length × width of a wall.

GAEB prescribes the format of these rows: 80 characters in fixed columns, defined by the
rules [REB 23.003](https://www.bast.de/DE/Publikationen/Regelwerke/Verkehrstechnik/V-REB-VB/REB-VB-Inhalt.html)
for electronic construction billing (Regelungen für die elektronische Bauabrechnung).

The number of the formula for a free expression is 91. Such a row ends with `=` and has an
address, by which other rows can refer to it:

```python
def row(expression: str, address: str) -> str:
    return f"{'':29}91{expression:<38}{address:<11}"


line = gaeb.QuantityDeterminationLine(takeoff=row("2.5*3.0=", "0001A0"))


def measure(item: gaeb.Item) -> gaeb.Item:
    if item.full_number != "01.0010":
        return item
    return item.__replace__(
        quantity_determination=gaeb.QuantityDetermination(lines=(line,))
    )


takeoff, changes = package.create_quantity_determination(order)
takeoff = gaeb.edit(takeoff, gaeb.Item, measure)
for item in gaeb.find_all(takeoff, gaeb.Item):
    if item.quantity_determination is not None:
        print(item.full_number, item.quantity_determination.quantity)
```

The library calculates `quantity_determination.quantity` from the rows instead of taking it
from the file. It has three decimals. It is `None` if a row does not follow the rules, for
example because it refers to a row that does not exist or contains `3 * -4` instead of
`3 * (-4)`. A written file then contains no quantity for this item. If no row contains a
calculation, the library keeps the quantity from the file or the one you set.

The library uses the edition of 2009, which rounds only the result. A file can also name
the edition of 1979. Other programs may round every row of it, so that the last decimal
differs.

The rows can refer to rows of other items. Attached files, such as photos and drawings,
are in `document.bill_of_quantities.attachments`.

This quantity does not change the `quantity` or `billed_quantity` of the item, and therefore
no amount either. The invoice bills it.

## Invoices

An invoice (Rechnung) contains the bill of quantities with the billed quantities and an
`Invoice` with the rest. It is made from the order and the quantity determinations:

```python
invoice, changes = package.create_invoice(order, [first_takeoff, second_takeoff])
details = invoice.invoice or gaeb.Invoice()
details = details.__replace__(number="2026-17", kind="deduction")
invoice = invoice.__replace__(invoice=details, creation=creation)
print(invoice.bill_of_quantities.totals.total_net)
```

The billed quantity of an item follows from the rows of all these quantity determinations
together, because a contractor may send only the new rows each month, and they can refer to
earlier ones. If you know a quantity but have no rows, set `quantity` in the quantity
determination of the item, as in `gaeb.QuantityDetermination(quantity="7.5")`. It is added to
the result of the rows. An item without either is billed with the quantity 0.

The package also takes into account:

- **Change orders:** the orders that you added after this one add or replace items, as
  [described above](#change-orders).
- **Cash discounts (Skonto):** the parties agree on them once. The invoice gets those of the main
  order, as `invoice.cash_discounts`, and they also apply to the change orders. Remove them if
  they are only for the final invoice, because GAEB has no field for this.
- **Earlier invoices:** `previous_invoices` contains the number, date, kind and totals of each
  invoice in the package.
- **Discounts:** a discount that is an amount becomes a percentage, so that a partial invoice
  contains only a part of it. An agreed `lump_sum` stays; remove it if the invoice is only for
  a part of the work.

Only the billed quantity counts. An item without it has no amount, even if it is a lump sum.
Every item that has one counts, also alternatives and provisional items, because an invoice
contains only work that was done. The whole quantity has the price `price.unit`: if there is
another one for the quantity above 110 % (`price.above_110`), bill that part as an item of its
own.

The `kind` of an interim invoice (Abschlagsrechnung) is `"deduction"`, and that of the last
one `"final account"`. `settlement` says whether the billed quantities contain all work so far
(`"accumulated"`) or only that of the period (`"periodic"`). This depends on which quantity
determinations you pass.

You have to fill in the total of the invoice and the `shares` that lead to it, such as
retentions and earlier payments. The client defines how they are calculated. In the simplest
case they are the totals of the bill. The bill needs a VAT rate for this: without one,
`vat_amount` and `total_gross` are `None`.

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
to_do = invoice.notices()
```

`to_do` lists the other fields that an invoice needs, such as the issuer with the tax number.

An invoice supplement (`create_invoice_supplement`) goes with an electronic invoice of another
format, such as XRechnung. It has the same bill, but only the number of that invoice, the
issuer and the period of the work.

## Costs of a project

A cost determination (Kostenermittlung) contains the costs of a construction
project by building elements, for example by DIN 276. A construction cost catalogue
(Baukostenkatalog) has the same structure but belongs to no project. Both can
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

GAEB has two ways to write the numbers of the elements, and `costs.numbers` says which one
the file uses. With `"part"` (50.1 and 51.1), every level has only its own part (`number`).
With `"full"` (50.2 and 51.2), it has the full number (`full_number`), such as `133.0.1`. To
change it, set `numbers` and call `convert` with the version of the document. A full number
that does not start with the one above it, such as 310 below 300, cannot be restored from the
parts: it comes back as `300.310`, and `changes` contains it.

If a cost determination has a single bill of quantities, `create_cost_estimate` makes a
document of this bill, and `create_cost_determination` does the reverse.

## Calculation of the prices

A calculation (Kalkulationsdaten) is a bill of quantities with the costs behind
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

A trade business inquires about articles, gets a quotation, orders and gets a confirmation.
These files have no bill of quantities but an order with a flat list of articles. All four
have the same content, so a quotation is the inquiry with prices:

```python
trade = gaeb.WorkPackage()
inquiry = gaeb.Document.from_xml(Path("inquiry.x93").read_bytes())
quotation, changes = trade.create_quotation(inquiry)


def offer(item: gaeb.OrderItem) -> gaeb.OrderItem:
    return item.__replace__(net_price=prices[item.article_number])


quotation = gaeb.edit(quotation, gaeb.OrderItem, offer)
```

`create_purchase_order` and `create_purchase_order_confirmation` continue from there. Keep the
`id` and the `references` of the articles: with them, the other side finds the items of its own
file and of its bill of quantities.

The library calculates no totals of an order, because GAEB does not define whether a net
price is for one unit or for the whole item. The
[domain documentation](gaeb-schema/processes/trade.md#prices) explains this. A bill of
quantities does not become an order of articles either.

## Python details

### Types

The [model](model/README.md) and the [glossary](gaeb-schema/README.md#glossary) use the
names of Rust. This is what they are in Python:

| Rust | Python |
| --- | --- |
| struct | immutable class; the constructor takes keyword arguments |
| enum with content, e.g. `Entry` | one class per variant, e.g. `Entry.Item`, with the content in `value` |
| value list, e.g. `YesNo` | `str` with the text used in the XML, e.g. `"Yes"` |
| `DocumentKind`, `Version` | `str` with the name, e.g. `"bid"`, `"3.3-2021"` |
| `String` | `str` |
| `Vec`, array | `tuple` |
| `Amount` | `Decimal` |
| `Display` of `Text` | `str(text)` |
| `Error` | `gaeb.Error`, a `ValueError` |

The field `class` is called `class_`, because `class` is a keyword in Python.

The documentation of a field names the texts of its value list. Most lists accept other
texts too, because a file may contain them.

Documents and their parts can be pickled, for example to send them to another process. A
document keeps its amounts, but a part on its own loses them. A bid that was read from a file
loses the sums that its markup items apply to, and its totals become `None`: send its XML
instead. A `Notice` and a `PriceComparison` cannot be pickled: send `str(notice)`, or the package.

### Performance

Reading a field copies its value. In a loop, store large values such as
`document.bill_of_quantities` in a variable.

The methods of `Document` and `WorkPackage` that work on a whole document release the GIL, so
other threads can run in the meantime. `edit`, `find_all` and `__replace__` do not. In
`asyncio`, use a thread to avoid blocking the event loop:

```python
document = await asyncio.to_thread(gaeb.Document.from_xml, xml)
```

## Rust

The names are the same as in Python, except for those in the [table](#types) above. The classes
of the model are in the module `model`. Documents are mutable, and a method that fails leaves
the document as it was:

```rust
use std::error::Error;
use std::fs;

use bimrails_gaeb::model::Price;
use bimrails_gaeb::{Document, Version};

fn main() -> Result<(), Box<dyn Error>> {
    let mut document = Document::from_xml(fs::read("estimate.x82")?)?;
    document.edit(|price: &mut Price| price.discount_percent = None);
    for change in document.convert(Version::V3_2)? {
        println!("{change}");
    }
    for notice in document.notices() {
        println!("{notice}");
    }
    fs::write("copy.x82", document.to_xml()?)?;
    Ok(())
}
```

The methods `create_…` of a [`WorkPackage`](#the-documents-of-a-work-package) take the version
as an `Option`. The package holds each document in an `Arc`, so it can share it with your code
and with other packages.

After you have assigned to a field directly, call `calculate` to update the amounts, also
before you call `notices`.

The free functions `edit` and `find_all` do the same as the methods for a part of a document.
A changed part has no amounts until you call `calculate`.

For the full Rust documentation, run `cargo doc --open -p bimrails-gaeb` in the
repository.
