# Bill of quantities (80–87)

The central process: a client has construction work tendered and awards it. The
[quantity determination](quantity-determination.md) and the [invoice](invoice.md) build on
its bill of quantities.

## Phases

This is the usual order of the phases:

```mermaid
flowchart LR
    P81["81 Specification"] --> P82["82 Cost estimate"]
    P82 --> P83["83 Request for bids"]
    P83 --> P84["84 Bid"]
    P83 --> P85["85 Alternative bid"]
    P84 --> P86["86 Contract award"]
    P85 --> P86
    P86 --> P87["87 Order confirmation"]
    P86 --> P31["31 Quantity determination"]
    P31 --> P89["89 Invoice"]
    P86 --> P89
```

The overview shows
[who writes which document, and why](../01-processes-and-phases.md#who-writes-which-document-and-why).
All phases are about **the same bill of quantities**, and each file contains only what is
needed in its step.

### Universal BoQ data (80)

Any BoQ data, independent of a step, e.g. a library of items (Universelle LV-Daten). It has
almost everything that can occur in the other phases, except for "not offered", audit notes
and everything about time contracts.

### Specification (81)

The planner describes the work (Leistungsbeschreibung), usually without prices, and the
client checks the description. Every bidder will have to understand it in the same way and
to calculate safely with it (VOB/A § 7). The planner therefore writes one bill per trade,
takes the quantities from the drawings and uses standard texts such as those of STLB-Bau.

### Cost estimate (82)

The same bill with the prices that the planner expects (Kostenanschlag, in DIN 276 today
[Kostenvoranschlag](costs-and-calculation.md#the-stages-of-a-cost-determination)). It has the same
content as 81; only the meaning of the prices differs. The planner compares it twice: with
the [cost determination](costs-and-calculation.md#cost-determination-51) before the tender,
and with the bids afterwards. If it is kept up to date, it also serves for cost control
during construction. It is exchanged only between the client and the planner.

### Request for bids (83)

The client sends the bill to the bidders (Angebotsaufforderung), without prices but with the
deadline and the conditions. In a contract with unit prices, the client states the
quantities (VOB/A § 4). Only some gaps are left to the bidder: the prices, the text
complements of the bidder, e.g. the product, and free quantities.

A tender can contain alternatives and provisional items if the client has not decided yet.
Public clients should avoid them: VOB/A § 7 allows provisional items only as an exception,
and the VHB forbids both kinds.

### Bid (84)

The bidder enters the prices and fills the gaps (Angebotsabgabe). The bid is an offer to
conclude a contract, and it binds the bidder (BGB § 145). What is agreed is what the bid
says, so texts and quantities belong to it just like the prices.

The file does not repeat the texts of the client, because its schema has no place for them.
We read it as the short version of the bill that VOB/A § 13 allows. For that, the bidder
accepts the wording of the client as the only binding one, and the short version has all
ordinal numbers, in the same order and unchanged. The contract (86) states everything again.

The file does not mark alternatives and provisional items either. It shows the difference in
the prices: a bid has one total, so an item that is not part of it has only a unit price
("Nur Einh.-Preis"). The official sample file of version 3.1 shows a total for alternatives
all the same, so read on its own, its sum is too high. The quantity may be missing unless the
bidder had to determine it. It is then the total divided by the unit price.

The client checks the calculation, the technical content and the prices, and compares the
bids item by item. If the total of an item is not the quantity times the unit price, the
unit price counts (VOB/A § 16c).

### Alternative bid (85)

The bidder proposes a different execution (Nebenangebot), if the client has not ruled that
out (VOB/A § 8). The client has to understand work that is not in the tender, so this file is
complete where it differs. Each category, item, markup item, remark and performance
description can be marked as identical, modified, new or dropped; without a mark it is
identical. Only modified and new items are given in full. Identical ones have only the
content of a bid (84), and dropped ones only their ordinal number.

### Contract award (86)

The client accepts a bid (Auftragserteilung), which concludes the contract. From now on, this
bill says what is owed and at what price: it has the texts of the tender, the prices of the
bid and the decision about alternatives and provisional items. If the client changes anything
in the bid, the award is a new offer (BGB § 150), and the bidder has to declare whether they
accept it (VOB/A § 18).

### Order confirmation (87)

The contractor confirms the contract (Auftragsbestätigung). The content is that of 86, apart
from details.

## Content per phase

● = included, ○ = partly, – = not included. The columns 31 and 89 belong to the processes
[quantity determination](quantity-determination.md) and [invoice](invoice.md).

| Information | 81/82 | 83 | 84 | 85 | 86/87 | 31 | 89 |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| Breakdown and ordinal numbers | ● | ● | ● | ● | ● | ● | ● |
| Descriptions (texts) | ● | ● | ○ | ● | ● | – | ● |
| Item kinds and flags | ● | ● | – | ● | ● | – | ● |
| Tendered quantity | ● | ● | ● | ● | ● | – | – |
| Free quantity | ● | ● | – | ○¹ | ● | – | ○¹ |
| Partial quantities | ● | ● | – | ● | ● | – | – |
| Predicted quantity | ● | – | – | – | ● | – | – |
| Measurement | ● | ● | ● | ● | ● | ● | ● |
| Billed quantity | ○² | – | – | – | – | – | ● |
| Unit price and components | ● | – | ● | ● | ● | – | ● |
| Price range (from/mean/to) | ● | – | – | – | – | – | – |
| Total price and totals | ● | – | ● | ● | ● | – | ● |
| Bidder comment | ● | – | ● | ● | ● | – | – |
| "not offered" | – | – | ● | – | – | – | – |
| Awarded alternative / provisional item | ● | – | – | – | ● | – | ● |
| Change orders | ● | ● | – | – | ● | – | ● |
| Opening date, award period, place of submission | ● | ● | – | – | – | – | – |
| Contract data, warranty | ● | ● | – | – | ● | – | – |
| Master agreement details | ● | ● | – | – | ● | – | – |
| Call order details | ● | – | – | – | – | – | – |
| Audit notes | – | – | – | – | – | – | ● |
| Invoice shares, payments | – | – | – | – | – | – | ● |

¹ only on sub-descriptions

² not meant for these phases, see [invoice](invoice.md#bill-of-quantities)

## Breakdown of the work

The page on the document structure describes the
[general structure](../02-document-structure.md#the-subject-the-bill-of-quantities):
categories, items and ordinal numbers.

```mermaid
flowchart TB
    BOQ["Bill of quantities"] --> L1["Lot 1"]
    BOQ --> L2["Lot 2"]
    L1 --> A1["Division / trade"]
    A1 --> T1["Title"]
    T1 --> P1["Item"]
    T1 --> P2["Item"]
    T1 --> H["Remark"]
    LGR["Lot group"] -.groups.-> L1
    LGR -.-> L2
```

- **Lots** are parts that can be awarded separately. A lot is always at the top level.
  Several lots can be grouped into **lot groups** without changing the breakdown.
- **Remarks** are texts without quantity and price. They stand before the part of the bill
  they refer to.
- **Performance descriptions** are texts that several items share. They stand before the
  items that refer to them.
- Categories can be base or alternative categories, or be omitted.

The following applies to the whole BoQ, besides the scheme of the ordinal numbers:

- name and label, date, CPV codes (the vocabulary of the EU for public contracts)
- whether it contains short texts, long texts or both
- the **unit price components** (none or 2 to 6, e.g. wages, materials, plant, other)
- the time unit for time values
- the [catalogues](../03-cross-cutting-patterns.md#classification-by-catalogues) used

## The item

### Item kinds

An item can have several of these properties at the same time. The exception is the markup
item: it is an item kind of its own without quantity and unit price and can only be
combined with base/alternative, provisional, hourly work, key item, reference/repetition
description and "omitted".

| Kind | Meaning |
|---|---|
| Normal item | is executed and billed by quantity |
| Provisional item | is executed only if needed; counts towards the total or not, as the client sets; whether it was awarded is marked later |
| Base and alternative item | variants of the same work, all of which the bidder has to offer; the client chooses one, usually before the award; alternatives do not count towards the total |
| Lump-sum item | fixed price; the quantity is 1 or missing, in an invoice also a part of 1 |
| Hourly item | billed by time spent |
| Key item (Schwerpunktposition) | a flag that GAEB does not explain |
| Markup item | percentage of other items, see below |
| Reference and repetition description | the reference has the full text; the repetition refers to it and gives only the differences |
| Use of provided plant | plant for a duration (minutes to months): base period, extension, rent or dismantling; an extension can refer to the items for the base period |
| Leading description with sub-descriptions | one shared text, below it numbered sub-descriptions, possibly with their own quantity and unit price |
| Omitted item | stays in the BoQ but is not executed |

A **markup item** applies to one of these:

- all items before it in its category
- the marked items before it, back to the previous markup item or the start of the category
- listed items, or parts of their quantities

If two markup items follow each other directly, both apply to the same items.

For the first kind, the official sample file of version 3.1 contradicts the documentation of
all versions: it starts after the previous markup item and not at the start of the category.
The library follows the documentation.

Further flags ask the bidder for something, such as a breakdown of the unit price, or are
only set later: "not offered", "provisional item awarded", and for base and alternative
items "awarded". If an alternative is awarded, it is marked as awarded (`AltAccept`) and
its base as put aside (`BasReject`). The documentation describes these two states but not
the English values, so the assignment is an interpretation. The base is put aside even if
only the alternative is marked. Items belong to the same group only within a category,
categories only within the same hierarchy level.

### Quantities

GAEB knows **different quantities for the same item**, depending on the process step. Every
quantity has a **unit** (m, m², pcs, h, lump sum, …).

| Quantity | Meaning |
|---|---|
| tendered quantity (Vordersatz) | the quantity the bid refers to |
| free quantity | the bidder determines the quantity and enters it in the bid; the tender contains no quantity |
| predicted quantity | forecast |
| partial quantities | split of the quantity, e.g. by cost units or construction phases (absolute or in percent) |
| measured quantity | see [quantity determination](quantity-determination.md) |
| billed quantity | see [invoice](invoice.md) |

### Prices

| Price information | Meaning |
|---|---|
| Unit price (UP) | price per unit of quantity |
| UP above 110 % | separate unit price for quantities above 110 % of the tendered quantity |
| Unit price components | split of the UP by the components defined for the BoQ |
| Total price (TP) | quantity × UP, after discount |
| Discount | percentage discount on the item |
| Price range | from / mean / to, each also for the wage component; only for catalogue data |
| Time allowance | time required in the time unit defined for the BoQ |
| VAT | separate tax rate of the item; if missing, the parent one applies |
| Price information | flag for the kind of price (scope, up to, approximately, lump sum); only for maintenance |

### Other content

- **Product details**: manufacturer, brand, article number, quantity per article
- **Bidder comment**: only if the client has allowed comments
- **Sustainability data**: indicators such as CO₂ emissions, per life cycle phase
- the measurement, [cost approaches](costs-and-calculation.md#calculation-52) and audit notes

## Descriptions (texts)

Items, markup items, remarks and performance descriptions have a description. Only
the long text is binding for the work.

| Part | Content |
|---|---|
| Short text | brief label, only partly formattable (paragraphs, line breaks, style; no lists, tables or images) |
| Long text | complete description, formatted (paragraphs, lists, tables, images) |
| Text complements | numbered gaps in the text, e.g. "Make: ……", to be filled by the client or the bidder; in short texts only by the client |
| Standard text key | reference to a standard text: a key of STLB-Bau or a number of StLB or StLK, German collections of texts for construction work |
| Catalogue number | number of the item in the BoQ it comes from (Mutter-LV) |
| Attachments | references to external documents, only in the long text |

In the phases 80 to 82, the texts are optional, and a standard text key alone is enough. From
the request for bids (83) on, there is a long text (with or without a short text) or only a
short text; a standard text key can only be added to it. The bid (84) is the exception
described [above](#bid-84).

A category has only a label, which can have several lines.
