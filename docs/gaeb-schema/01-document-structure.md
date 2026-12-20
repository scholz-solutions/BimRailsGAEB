# 1. Structure of a GAEB document

Every GAEB document has the same outer structure, whatever the transaction and phase.
Only the content of the transaction differs.

```mermaid
flowchart TB
    D["GAEB document"] --> A["Exchange information"]
    D --> P["Project"]
    D --> V["Transaction"]
    D --> X["Additional texts"]
    V --> PH["Phase"]
    V --> R["Transaction frame<br/>award, invoice, order details …"]
    V --> B["Parties and places"]
    V --> G["Subject<br/>bill of quantities, articles, costs, rooms"]
```

## 1.1 The four parts

```text
GAEB document
├── Exchange information   always
├── Project                optional
├── Transaction            usually exactly one
│   ├── Phase              always (room book: in the exchange information)
│   ├── Transaction frame  depending on the transaction
│   ├── Parties, places    depending on the transaction
│   └── Subject            depending on the transaction
└── Additional texts       optional, repeatable
```

| Part | Content |
|---|---|
| **Exchange information** | Information about the file itself, not about the domain data: GAEB version and its release date, creation date and time, generating software and converter, test certificate |
| **Project** | Project name, project ID and label, short description; project-wide settings: currency, decimal places of unit prices, whether bidder comments and alternative bids are allowed; catalogue assignments and additional texts |
| **Transaction** | the domain content, see below |
| **Additional texts** | free texts for the whole document, each with a full version and an optional short version |

Deviations:

- In **quantity determination** the project is not next to the transaction but inside
  it, and only as a reference (project name and ID).
- The **time contract** has no project information.
- In **bid submission** (84) the project contains only the project name (mandatory),
  project ID and label.
- In the **room book** (61) the project contains only the project name and description
  (both mandatory), project ID and label.
- **Additional texts** for the document are missing in bid submission (84), quantity
  determination (31), time contract and room book (61).
- The **trade invoice** (99) may contain several transactions; in the **price
  comparison** (84P) the transaction is optional.
- In the **room book** (61) the phase is in the exchange information instead of the
  transaction.

## 1.2 The transaction

The transaction starts with the **phase** (exceptions: in the room book it is in the
exchange information, in quantity determination it follows the project reference and
the measurement information). Then follows, depending on the kind of transaction:

### Award (80–87, 52, time contract)

```text
Award
├── Phase
├── Award information        procedure, currency, dates, contract, warranty,
│                            securities, change orders, maintenance,
│                            framework contract, cash discount (up to three levels),
│                            catalogue assignments
├── Call-off order details   only in 81, 82, 52 and in the call-off order (86ZE)
├── Client
├── Requiring body           repeatable
├── Bidder / contractor
├── Place of execution       repeatable, each with an optional place of notification
├── Additional texts         repeatable
├── Bill of quantities       → section 1.3
└── Wage change              wage escalation with scope
```

Which of these parts occur depends on the phase. Bid submission (84), for example,
contains only phase, award information, bidder, bill of quantities and wage change; the
bidder is mandatory there, the client is missing.

### Invoice (89, 89B)

```text
Invoice
├── Phase
├── Client, requiring body, contractor, place of execution (mandatory),
│   place of notification, additional texts
├── Bill of quantities       with billed quantities and audit notes
├── Invoice header           89: number, date, kind, credit note, billing kind,
│                            sequence number, service period
│                            89B: service period, reference to an invoice number
├── Invoice issuer           address, tax number (both mandatory)
├── Invoice recipient        address (mandatory), tax number (optional); only 89
├── Audit notes
├── Budget item, booking number, note on quantity determination
├── Invoice components       base amount, retentions, contractual penalty, deductions …
├── Payment terms            up to three cash discount levels
├── Payments made
├── Invoices issued
└── Gross invoice amount
```

The invoice information (89B, for XRechnung or ZUGFeRD) contains only the front part up
to the invoice issuer. The invoice header is optional there and contains only the
service period and the reference to the invoice number.

### Trade (93–99)

```text
Trade transaction
├── Phase
├── Transaction information  numbers, dates, delivery, currency, discounts, cash discount,
│                            raw material quotations
├── Supplier, customer, delivery place, planner
├── Invoice information      for the trade invoice
└── Article items            repeatable, flat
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
│                            joint venture members, totals
└── Cost breakdown           cost sections, cost elements, dimension and
                             category elements
```

### Room book (61) and price comparison (84P)

```text
Room book                              Price comparison
├── Header  levels, catalogues         ├── Phase
└── Spatial breakdown                  ├── Tender  (structured like 83)
                                       ├── Additional texts
                                       └── Bidder list    one bid per bidder (structured like 84)
```

## 1.3 The subject: the bill of quantities

In most transactions the subject is a bill of quantities. It has three parts:

```text
Bill of quantities
├── Header        settings for the whole BoQ: name, ordinal number scheme,
│                 short/long text, unit price components, time unit,
│                 catalogues, totals
├── Body          sections (lots, divisions, titles) with items, note texts
│                 and execution descriptions, or a plain item list without
│                 sections; both are possible in all processes
└── Lot groups    grouping of lots, optional, repeatable; not in the time contract
                  and not in quantity determination
```

The bill of quantities (BoQ) is the domain core of almost all transactions. It describes
**which work is to be done in which quantity at which price**. A BoQ occurs in the
processes bill of quantities, time contract, invoice, quantity determination,
calculation, cost determination and price comparison (see
[chapter 2](02-processes-and-phases.md)). For all of them:

- **Bill of quantities**: the entire tendered work.
- **Sections** (divisions, titles, subtitles): domain breakdown, as deep as the defined
  number of levels. A section contains either further sections or items.
- **Items**: the actual work.

Which breakdown levels exist depends on the process: the time contract has no lots,
only sections and items.

### Ordinal number

Every item has an **ordinal number** (Ordnungszahl), for example `1.02.10.0040`. It is the domain
address of the item: through it bid, order, measurement and invoice for the same work
can be matched. How many levels the ordinal number has, how long each level is and whether it
contains digits or letters is set **once for the whole BoQ**.

### The item

In domain terms an item combines a **description of works**, a **quantity** and a
**price**. On top come properties that define how the item acts in the contract.

```mermaid
flowchart LR
    ITEM(("Item")) --> TEXT["What?<br/>Description of works"]
    ITEM --> QTY["How much?<br/>Quantity + unit"]
    ITEM --> PRICE["At which price?<br/>UP, TP, components"]
    ITEM --> KIND["How does it count?<br/>Item kind"]
    ITEM --> REF["What does it refer to?<br/>References, catalogues"]
```

Which of these parts a phase transfers depends on the process. Item kinds, quantities,
prices and texts are described by the process
[bill of quantities](processes/bill-of-quantities.md); the other processes name their
deviations.

## 1.4 The basic pattern

Across all transactions the same pattern repeats, at every level:

| Level | Header / frame | Content |
|---|---|---|
| Document | Exchange information, project | Transaction |
| Transaction | Phase, transaction frame, parties | Subject |
| Bill of quantities | Settings for the BoQ | Sections and items |
| Section | Label, flags, total | Subsections or items |

The frame always applies to the whole content below it.

---

← [Contents](README.md) · [2. Processes and phases](02-processes-and-phases.md) →
