# Structure of a GAEB document

Every GAEB document has the same outer structure. Only the content of the transaction
differs between the phases.

```mermaid
flowchart TB
    D["GAEB document"] --> A["Exchange information"]
    D --> P["Project"]
    D --> V["Transaction"]
    D --> X["Additional texts"]
    V --> PH["Phase"]
    V --> R["Transaction frame<br/>award, invoice, order details …"]
    V --> B["Parties and places"]
    V --> G["Subject<br/>bill of quantities, articles, costs"]
```

## The four parts

| Part | Occurs | Content |
|---|---|---|
| **Exchange information** | always | Version and edition of GAEB, date and time, the program that wrote the file and the one that converted it, certificate |
| **Project** | optional | Name, ID, title and description; settings for the whole project: currency, decimals of unit prices, whether comments of bidders and alternative bids are allowed |
| **Transaction** | once | The actual content, see below |
| **Additional texts** | any number | Free texts, each with a full version and an optional short one |

The exchange information describes the program that writes the file. It must not be copied
from another file, for example from the tender into the bid.

Deviations:

- In **quantity determination** (31) the project is not next to the transaction but inside
  it, and only as a reference (project name and ID).
- The **time contract** has no project information.
- In a **bid** (84) the project contains only the project name (mandatory), project ID and
  label.
- **Additional texts** for the document are missing in the bid (84), quantity
  determination (31) and time contract.

## The transaction

The transaction starts with the **phase**; only in quantity determination, the project
reference and the measurement information come first. The rest depends on the kind of
transaction.

### Award (80–87, 52, time contract)

```text
Award
├── Phase
├── Award information        see "Contract and award frame"
├── Individual order         only in 81, 82, 52 and in the individual order (86ZE)
├── Client
├── Requester                repeatable
├── Bidder / contractor
├── Construction site        repeatable, each with an optional place to notify
├── Additional texts         repeatable
├── Bill of quantities       see "The subject: the bill of quantities"
└── Wage change              wage escalation with scope
```

Which of these parts occur depends on the phase. A bid (84), for example, contains only
phase, award information, bidder, bill of quantities and wage change. The
[contract and award frame](03-cross-cutting-patterns.md#contract-and-award-frame) lists
what the award information contains.

### Invoice (89, 89B)

```text
Invoice
├── Phase
├── Client, requester, contractor
├── Construction site        optional, repeatable, each with an optional place to notify
├── Additional texts         repeatable
├── Bill of quantities       optional, with billed quantities and audit notes
├── Invoice header           89: number, date, kind, credit note, settlement,
│                            sequence number, service period
│                            89B: service period, reference to an invoice number
├── Invoice issuer           address, tax number (both mandatory)
├── Invoice recipient        address (mandatory), tax number (optional)
├── Audit notes
├── Budget item, booking number, note on quantity determination
├── Invoice shares           base amount, retentions, contractual penalty, deductions …
├── Payment terms            up to three cash discount levels
├── Payments made
├── Invoices issued
└── Gross invoice amount
```

89B ends with the invoice issuer, and its header is optional.

### Trade (93, 94, 96, 97)

```text
Trade transaction
├── Phase
├── Transaction information  numbers, dates, delivery, currency, discounts, cash discount,
│                            raw material prices
├── Supplier, customer, delivery place, planner
└── Order items              repeatable, flat
```

### Quantity determination (31)

```text
Quantity determination
├── Project reference
├── Measurement information  procedure, order, construction measure, period, creator, checker
├── Phase
├── Client, contractor
└── Bill of quantities       optional reference (BoQ name, BoQ ID), breakdown,
                             catalogues, catalogue assignments, attachments, items with measurement
```

### Cost determination (50.1, 50.2, 51.1, 51.2)

```text
Cost determination
├── Phase
├── Bills of quantities      repeatable, optional
├── Header                   kind, method, price level, breakdown, catalogues,
│                            consortium members, totals
└── Cost breakdown           cost sections, cost elements, dimension and
                             category elements
```

## The subject: the bill of quantities

In most transactions the subject is a bill of quantities. It describes **which work is to
be done in which quantity at which price** and has three parts:

```text
Bill of quantities
├── Header        settings for the whole BoQ: name, ordinal number scheme,
│                 short/long text, unit price components, time unit,
│                 catalogues, totals
├── Body          categories (lots, divisions, titles) with items, remarks
│                 and performance descriptions, or a plain item list without
│                 categories; both are possible in all processes
└── Lot groups    grouping of lots, optional, repeatable; not in the time contract
                  and not in quantity determination
```

**Categories** break the work down into a fixed number of levels. A category contains
either further categories or items. Lower levels can be left out: in one BoQ, some items
can be in a subtitle and others directly in a title.

An **item** is the actual work: a **description of works**, a **quantity** and a **price**.
Its kind says how it counts in the contract. The page on the
[bill of quantities](processes/bill-of-quantities.md#the-item) describes all of this, and
the other processes name their deviations.

### Ordinal number

Every item has an **ordinal number** (Ordnungszahl), for example `1.02.10.0040`. It
identifies the same work in the bid, the order, the measurement and the invoice, so it must
not change from the tender to the bid and from the order to the invoice. It has to be unique
in the BoQ, including all change orders. The schemas cannot express this; only the technical
documentation says so (chapter 4.2.1).

How many levels the ordinal number has, how long each level is and whether it contains
only digits is set **once for the whole BoQ**. There can be at most five levels above the
item, including the lot, and the whole number has at most 14 characters. An index of one
character can follow the item number. The dots are only for display.
