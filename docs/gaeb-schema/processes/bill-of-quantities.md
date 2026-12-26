# Bill of quantities (80–87)

The central process: a client has construction work tendered and awards it. The
[quantity determination](quantity-determination.md) and the [invoice](invoice.md) build on
its bill of quantities.

## Phases

This is the usual order of the phases:

```mermaid
flowchart LR
    P81["81 Description of works"] --> P82["82 Cost estimate"]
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

| Phase | Purpose | From → to |
|---|---|---|
| 80 Universal BoQ data (Universelle LV-Daten) | Any BoQ data, independent of a step in the process, e.g. a library of items | any |
| 81 Description of works (Leistungsbeschreibung) | The work to be done, usually without prices | not defined; typically planner → client |
| 82 Cost estimate (Kostenanschlag) | The BoQ with estimated prices, a basis for the award and, if it is kept up to date, for cost control during construction | not defined; typically planner → client |
| 83 Request for bids (Angebotsaufforderung) | The tender, without prices | client → bidders |
| 84 Bid (Angebotsabgabe) | The prices of the bidder | bidder → client |
| 85 Alternative bid (Nebenangebot) | A proposal for a different execution, if the client allows it | bidder → client |
| 86 Contract award (Auftragserteilung) | The contract: agreed work and prices | client → contractor |
| 87 Order confirmation (Auftragsbestätigung) | The contractor confirms the contract | contractor → client |

### Content per phase

All phases are about **the same bill of quantities**. Each file contains only what is
needed in its step:

- **80** has almost everything that can occur in the other phases, except for "not offered",
  audit notes and everything about time contracts.
- **81 and 82** have the same content. Only the meaning of the prices differs.
- **84** is a response, not a complete bill: prices, quantities, text complements, products
  and comments, matched to the tender by the ordinal numbers. The texts are left out, except
  for the text complements, which keep the numbers they have in the tender. Only together
  with the tender does the bid form a complete bill.
- **85** is a complete bid. Each category, item, markup item, remark and performance
  description can be marked as identical, modified, new or dropped; without a mark it is
  identical. Only modified and new items are given in full. Identical ones have only the
  content of a bid (84), and dropped ones only their ordinal number.
- **87** has the same content as 86, apart from details.

● = included, ○ = partly, – = not included. The columns 31 and 89 belong to the processes
[quantity determination](quantity-determination.md) and [invoice](invoice.md).

| Information | 81/82 | 83 | 84 | 85 | 86/87 | 31 | 89 |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| Breakdown and ordinal numbers | ● | ● | ● | ● | ● | ● | ● |
| Description of works (texts) | ● | ● | ○ | ● | ● | – | ● |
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
| Individual order details | ● | – | – | – | – | – | – |
| Audit notes | – | – | – | – | – | – | ● |
| Invoice shares, payments | – | – | – | – | – | – | ● |

¹ only on sub-descriptions

² not meant for these phases, see [invoice](invoice.md#bill-of-quantities)

## Breakdown of the work

The page on the document structure describes the
[general structure](../01-document-structure.md#the-subject-the-bill-of-quantities):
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
| partial quantities | split of the quantity, e.g. by cost centres or construction phases (absolute or in percent) |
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

## Description of works (texts)

Items, markup items, remarks and performance descriptions have a description of works. Only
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
described [above](#content-per-phase).

A category has only a label, which can have several lines.
