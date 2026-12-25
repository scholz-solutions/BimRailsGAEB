# 2.7 Trade (93–99)

## Purpose

Exchange between a trade business (customer) and a wholesaler (supplier) about articles
and services. Trade follows a different logic than the award: **flat article lists
instead of a structured breakdown of work**.

## Phases

```mermaid
flowchart LR
    P93["93 Price inquiry"] --> P94["94 Quotation"]
    P94 --> P96["96 Purchase order"]
    P96 --> P97["97 Order confirmation"]
    P97 --> P98["98 Delivery note"]
    P98 --> P99["99 Invoice"]
```

Delivery note (98) and invoice (99) are still beta, so the library
[does not support them](../README.md#beta-phases). For version 3.1, gaeb.de has trade
schemas only in edition 2007-11, not in 2009-12. The order in the diagram is inferred
from the domain.

## Phase transitions

All trade phases have the same structure; they differ in meaning (inquiry, quotation or
order quantity etc.). The only exception: the invoice (99) may combine several
transactions in one file, all other phases exactly one.

The numbers of the transactions are named in the schema after the phase in which they
arise, and can be carried along in the following phases:

| Number | Arises in |
|---|---|
| Inquiry number | 93 Price inquiry |
| Quotation number | 94 Quotation |
| Order number | 96 Purchase order |
| Order confirmation number | 97 Order confirmation |

Further phase-related details according to the schema: the deadline for returning the
price inquiry (93) and the price validity of the quotation (94) share the same field. As
the delivery kind, 98 and 99 additionally provide delivery, pick-up and drop shipment.

## Content

| Term | Meaning |
|---|---|
| Transaction | Inquiry, quotation, order, order confirmation number, delivery date and kind, price validity, currency, discounts and surcharges on the whole transaction, cash discount, raw material quotations (e.g. copper price) |
| Partner | Customer, supplier, delivery place, planner |
| Article item | Article (EAN, article numbers of supplier, customer, catalogue), quantity, unit, text, list and net price, price basis, discounts, delivery place, raw material shares |
| Reference to the BoQ | Ordinal number of the customer and of the supplier per article |
| Invoice data | in domain terms for the invoice (99): invoice number and date, totals per tax rate, invoice amount, cash discount |

Items can be normal, alternative or contingency items and form bill-of-materials
structures (main items and sub-items).

In a set, the quantities of the sub-items are those for one unit of the main item. The
sub-items are only for information.

### Prices

Discounts and surcharges (price modifications) apply in the order in which they appear,
first those of the item and then those of the transaction. Each is a percentage, an
amount or a factor. One can depend on a raw material quotation, and one of the type
`info` is only for information.

GAEB does not define clearly what the net price of an item is for. The rules in the
[GAEB wiki](https://itek-wissen.atlassian.net/wiki/spaces/GW/pages/32866396) say one
unit of the quantity, an example there gives the price of the whole item, and some
programs divide by the price basis. The library therefore keeps all trade prices as they
are and calculates no totals.

### Errors in the schemas

| Version | Error |
|---|---|
| 3.1 | The names of the customer are misspelled, e.g. `CostumerInfo` and `CustumerArtNo` |
| 3.1 | A price modification cannot refer to a raw material quotation, because the schema declares the reference as a new identifier |
| 3.2 | The weight shares of a raw material quotation are misspelled as `WeigthPart` |

The library reads and writes these names and calls the fields the same in all versions.

## Interfaces to other processes

| To | What | How |
|---|---|---|
| [Bill of quantities](bill-of-quantities.md) | Reference of articles to BoQ items | Ordinal number of the customer and of the supplier per article; the scheme of these ordinal numbers is set in the transaction, separately for customer and supplier |

---

← [2.6 Invoice](invoice.md) · [Contents](../README.md) · [3. Cross-cutting domain patterns](../03-cross-cutting-patterns.md) →
