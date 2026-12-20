# 2.4 Bill of quantities (80–87, 84P)

## Purpose

The central transaction: a client has construction work tendered and awards it.
Measurement and billing are separate processes
([quantity determination](quantity-determination.md), [invoice](invoice.md)) that build
on the bill of quantities of this process.

## Phases

```mermaid
flowchart LR
    P81["81 Description of works"] --> P82["82 Pre-tender estimate"]
    P82 --> P83["83 Invitation to tender"]
    P83 --> P84["84 Bid submission"]
    P83 --> P85["85 Alternative bid"]
    P84 --> P86["86 Contract award"]
    P85 --> P86
    P86 --> P87["87 Order confirmation"]
    P86 --> P31["31 Quantity determination"]
    P31 --> P89["89 Invoice"]
    P86 --> P89
```

| Phase | Domain step | From → to |
|---|---|---|
| 81 Description of works (Leistungsbeschreibung) | Planner describes the work | Planner → client |
| 82 Pre-tender estimate (Kostenanschlag) | Work with estimated prices; according to the technical documentation the basis for decisions on awards and execution and, when updated, for cost control during construction (for the stage of cost determination with the same name see [costs and calculation](costs-and-calculation.md#phase-transitions)) | Planner → client |
| 83 Invitation to tender (Angebotsaufforderung) | Tender to bidders, without prices | Client → bidder |
| 84 Bid submission (Angebotsabgabe) | Bidder submits prices | Bidder → client |
| 85 Alternative bid (Nebenangebot) | Bidder proposes a different execution | Bidder → client |
| 86 Contract award (Auftragserteilung) | Contract: agreed work and prices | Client → contractor |
| 87 Order confirmation (Auftragsbestätigung) | Contractor confirms the contract | Contractor → client |
| 80 Universal BoQ data (phase name in the schema: LV Katalog) | almost everything that can occur in the BoQ phases (see [information flow](#information-flow-across-the-phases)) | – |
| 84P Price comparison (Preisspiegel) *(beta)* | Comparison of all bids for one tender (see [price comparison](#price-comparison-84p-beta)) | – |

The directions and the order in the diagram are inferred from the domain; GAEB itself
only defines which content a phase has. 31 and 89 in the diagram belong to the processes
[quantity determination](quantity-determination.md) and [invoice](invoice.md).

## Phase transitions

What is carried over at a transition and what is added follows from the content of the
phases (matrix in the next section):

| Transition | Carried over | Added or removed |
|---|---|---|
| 81 → 82 | everything; both phases have the same content in the schema | only the meaning changes: estimated prices |
| 82 → 83 | Breakdown, texts, item kinds, quantities | Prices are dropped; the tender is price-free |
| 83 → 84 | Ordinal numbers and quantities | Bidder supplies prices, text complements, product details, comments and possibly "not offered"; the description of works only as long text, without short text, standard text key and attachments (see footnote ¹) |
| 83 → 85 | Ordinal numbers | Sections and items with status unchanged, new, modified or omitted; for new and modified the complete items are transferred, for "omitted" only the flag |
| 84/85 → 86 | Work and prices | Contract data, warranty, commissioned alternatives and contingency items |
| 86 → 87 | Content of the order; apart from details the schema of 87 matches that of 86 | Confirmation by the contractor |
| 83 + 84 → 84P | Tender and one bid per bidder | – |
| 86 → 31, 89 | Ordinal numbers, work and prices | Transition into the processes [quantity determination](quantity-determination.md) and [invoice](invoice.md) |

## Information flow across the phases

All phases of the award talk about **the same bill of quantities**. No phase invents a
new model; each phase is a **domain view** of the shared BoQ and contains only what is
transmitted in this step.

Phase 80 ("universal BoQ data") is the widest view: it contains almost everything that
can occur in the BoQ phases. Excluded are the flag "not offered" (only 84), audit notes
(only 89 and 89B) and all time contract parts (framework contract and call-off order
details, time contract item kinds, mark-up/mark-down). Framework contract details also
exist in 81–83, 86 and 87, call-off order details in 81 and 82; both are missing in 80,
84, 85 and 89. The bid procedure of the [time contract](time-contract.md) runs through
these phases.

### Who supplies what?

```mermaid
flowchart LR
    CL["Client / planner"] -- "Work, breakdown,<br/>quantities, texts" --> B["Bidder"]
    B -- "Prices, text complements,<br/>products, comments" --> CL
    CL -- "Contract: work + prices<br/>+ contract data" --> CO["Contractor"]
    CO -- "Measurement,<br/>billed quantities" --> CL
```

### Content per phase

● = included, ○ = partly, – = not included

The columns 31 and 89 show what passes to the processes
[quantity determination](quantity-determination.md) and [invoice](invoice.md).

| Information | 81/82 | 83 | 84 | 85 | 86/87 | 31 | 89 |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| Breakdown and ordinal numbers | ● | ● | ● | ● | ● | ● | ● |
| Description of works (texts) | ● | ● | ○¹ | ● | ● | – | ● |
| Item kinds and flags | ● | ● | – | ● | ● | – | ● |
| Tendered quantity | ● | ● | ● | ● | ● | – | – |
| Free quantity / partial quantities | ● | ● | – | ○³ | ● | – | ○³ |
| Expected quantity | ● | – | – | – | ● | – | – |
| Measurement | ● | ● | ● | ● | ● | ● | ● |
| Billed quantity | ○² | – | – | – | – | – | ● |
| Unit price and components | ● | – | ● | ● | ● | – | ● |
| Price range (from/mean/to) | ● | – | – | – | – | – | – |
| Total price and totals | ● | – | ● | ● | ● | – | ● |
| Bidder comment | ● | – | ● | ● | ● | – | – |
| "not offered" | – | – | ● | – | – | – | – |
| Commissioned alternative / contingency | ● | – | – | – | ● | – | ● |
| Change orders | ● | ● | – | – | ● | – | ● |
| Opening date, award period, place of submission | ● | ● | – | – | – | – | – |
| Contract data, warranty | ● | ● | – | – | ● | – | – |
| Framework contract details | ● | ● | – | – | ● | – | – |
| Call-off order details | ● | – | – | – | – | – | – |
| Audit notes | – | – | – | – | – | – | ● |
| Invoice components, payments | – | – | – | – | – | – | ● |

¹ In the bid (84) an item has only a long text, without short text, standard text key and
attachments; note texts and execution descriptions have a description of works there
only optionally. The schema also allows text in the long text; that the bidder only
returns its text complements in it is inferred from the domain. The match to the tender
is made via the ordinal number.

² Present in the schema, but according to the annotation intended only for phase 88,
which does not exist in 3.4.

³ In 85 and 89 the flag "free quantity" exists only on sub-descriptions; partial
quantities exist in 85, not in 89.

### What this means in domain terms

- **The tender (83) is price-free.** It contains everything the bidder needs to
  calculate, but no prices.
- **The bid (84) is a response, not a complete BoQ.** It contains prices, quantities and
  bidder contributions for the ordinal numbers of the tender. Only together with the
  tender does it form the complete bid. The price comparison (84P) puts exactly this
  together: one tender plus all bids.
- **The order (86) is the agreed overall picture.** It combines work, prices and
  contract data and is the basis for change orders and billing.
- **The measurement (31) needs only the ordinal numbers.** It transmits measurement rows
  and refers to a BoQ via the ordinal numbers, optionally also via BoQ name and BoQ ID.
  Only 80–84 and 52 carry a BoQ ID, the contract BoQ (86) does not. That the measurement
  belongs to the contract BoQ is inferred from the domain.
- **The invoice (89) replaces the tendered quantity with the billed quantity** and adds
  the commercial frame: invoice kind, sequence number of the billing (e.g. 3rd interim
  invoice), retentions, payments made, audit notes. It contains no award or contract
  data (dates, order, warranty), only the parties.
- **Pre-tender estimate (82) and description of works (81) differ only in meaning**, not
  in content; both may carry prices.

## Breakdown of the work

The general structure (sections, items, ordinal number) is described in
[chapter 1.3](../01-document-structure.md#13-the-subject-the-bill-of-quantities).
This process adds:

```mermaid
flowchart TB
    BOQ["Bill of quantities"] --> L1["Lot 1"]
    BOQ --> L2["Lot 2"]
    L1 --> A1["Division / trade"]
    A1 --> T1["Title"]
    T1 --> P1["Item"]
    T1 --> P2["Item"]
    T1 --> H["Note text"]
    LGR["Lot group"] -.groups.-> L1
    LGR -.-> L2
```

- **Lots**: parts that can be awarded separately. Several lots can be grouped into
  **lot groups** without changing the breakdown.
- Sections can also be marked as base/alternative sections or be omitted.
- Between sections and items there are **note texts** (explanations without their own
  work) and **execution descriptions** (shared descriptions that several items refer
  to).

### Settings for the whole BoQ

Besides the numbering scheme, the following apply to the whole BoQ:

- Name and label, date, CPV classification (EU procurement)
- whether short texts, long texts or both are transmitted
- the **unit price components** (none or 2 to 6, e.g. wages, materials, equipment,
  other)
- the time unit for time values
- the **catalogues** used (see [chapter 3](../03-cross-cutting-patterns.md))

Cost types are described by the process [costs and calculation](costs-and-calculation.md),
the measurement information by the process
[quantity determination](quantity-determination.md).

## The item

### Item kinds

An item can have several of these properties at the same time. The exception is the
surcharge item: it is an item kind of its own without quantity and unit price and can
only be combined with base/alternative, contingency, day work, key item,
reference/repetition description and "omitted".

| Kind | Domain meaning |
|---|---|
| Normal item | is executed and billed by quantity |
| Contingency item | is executed only if needed; counts towards the total with or without its total amount; whether it was commissioned is marked later |
| Base and alternative item | Variants of the same work; the client chooses one |
| Lump-sum item | fixed price independent of quantity |
| Day-work item | billed by time spent |
| Key item | marked as a key part of the work (GAEB only defines the flag, not its use) |
| Surcharge item | Surcharge on other items: on all items marked "to be surcharged", on all items of a section or on explicitly listed items and partial quantities |
| Reference and repetition description | refers to another item or execution description instead of repeating the text |
| Provision of equipment | Deployment over a duration in time units (minute to month): base deployment, extension, rent or removal; provision items can refer to one or more base deployment items (typically: extension) |
| Lead description with sub-descriptions | one shared text, below it sub-descriptions with their own number, quantity and unit price |
| Omitted item | stays in the BoQ but is not executed |

On top come requests to the bidder, such as "break down unit price", and flags that are
only set later: "commissioned" for base and alternative items, "contingency
commissioned", "not offered". "Commissioned" has two values, AltAccept and BasReject; the
schema does not explain them, by their names they mean "alternative commissioned" and
"base item rejected".

### Quantities

GAEB knows **different quantities for the same item**, depending on the process step:

| Quantity | Meaning |
|---|---|
| tendered quantity (Vordersatz) | the quantity the bid refers to |
| free quantity | flag "free quantity"; a quantity can be given additionally. The schema does not say who sets it |
| expected quantity | forecast, e.g. in the time contract |
| partial quantities | split of the quantity, e.g. by cost centres or construction phases (absolute or in percent) |

The measured quantity is described by the process
[quantity determination](quantity-determination.md), the billed quantity by the process
[invoice](invoice.md).

Every quantity has a **unit** (m, m², pcs, h, lump sum, …).

### Prices

| Price information | Meaning |
|---|---|
| Unit price (UP) | Price per unit of quantity |
| UP above 110 % | separate unit price for quantities above 110 % of the tendered quantity |
| Unit price components | Split of the UP by the components defined for the BoQ |
| Total price (TP) | Quantity × UP, after discount |
| Discount | percentage discount on the item |
| Price range | from / mean / to, each also for the wage component – only for catalogue data |
| Time allowance | time required in the time unit defined for the BoQ |
| VAT | separate tax rate of the item; if missing, the parent one applies |
| Price information | Flag for the kind of price (values scope / to / approx / lump), no amount of its own; only for maintenance |

### Bidder contributions

The bidder can supply more than the price on an item:

- **Text complements** that the tendering party provided as a gap in the text (e.g.
  "Make: ……")
- **Bidder comment**, if allowed
- **Product details**: manufacturer, brand, article number, quantity per article

### Further information on the item

- **Sustainability data** (indicators per life cycle phase)

Measurement, cost rates and audit notes are described by the processes
[quantity determination](quantity-determination.md),
[costs and calculation](costs-and-calculation.md) and [invoice](invoice.md).

## Description of works (texts)

Note texts and execution descriptions always have a description of works except in the
bid (84), items usually. An execution description can have several descriptions of
works.

| Part | Meaning |
|---|---|
| Short text | brief label, only partly formattable (paragraphs, divisions, line breaks, style information, text complements; no lists, tables or images) |
| Long text | complete description, formatted (paragraphs, lists, tables, images) |
| Standard text key | Reference to a standard text: key according to STLB-Bau or standard work number (StLB/STLK); from the invitation to tender (83) always in addition to the short or long text |
| Catalogue number | Number of the item in the parent BoQ |
| Text complements | intended gaps in the text; marked whether the tendering party or the bidder fills them |
| Attachments | References to external documents; only possible in the long text |

From the invitation to tender (83) on, a description of works contains either a long
text (with or without short text) or only a short text. In phases 80–82 the text is
optional; a description of works can there consist, e.g., only of a standard text key.

Additional texts always have a full version, optionally also a short version. Sections
have no description of works, only a (multi-line) label.

## Price comparison (84P, beta)

The price comparison is a **composition of existing phases**: the award part of a tender
(83) and one award part of a bid (84) per bidder. Inferred from the domain, it
represents what the awarding authority puts side by side to evaluate the bids; the
schema says nothing about this. The entire price comparison content (tender and bidder
list) is optional in the document; the schema provides no evaluation of its own, such as
a ranking.

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Quantity determination](quantity-determination.md) | Measurement for the items | Ordinal numbers, optionally BoQ name and BoQ ID; the phases 80–87 can also carry measurement information and measurements themselves |
| [Invoice](invoice.md) | Billing of the items | The invoice can contain a BoQ with billed quantities and audit notes |
| [Costs and calculation](costs-and-calculation.md) | Calculation and cost determination | 52 is a BoQ with cost types and cost rates; cost elements refer to BoQ items and BoQ sections via reference groups; the pre-tender estimate exists as phase 82 and as a stage of cost determination (51) |
| [Time contract](time-contract.md) | same BoQ structure; bid procedure | The time contract uses the BoQ structure with its own item kinds. Its bid procedure runs through the phases 81–84 and 86 with a framework BoQ, the call-off through 86ZE. 80 contains no time contract parts |
| [Trade](trade.md) | Reference of articles to BoQ items | Ordinal numbers of customer and supplier per article |

---

← [2.3 Room book](room-book.md) · [Contents](../README.md) · [2.5 Time contract](time-contract.md) →
