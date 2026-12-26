# Trade (93, 94, 96, 97)

A trade business (customer) and a wholesaler or manufacturer (supplier) exchange data about
articles and services. Trade follows a different logic than the award: **flat article lists
instead of a structured breakdown of work**. The client of the building is not involved. They
pay for the finished work, and the material is only one part of its price.

```mermaid
flowchart LR
    P93["93 Price inquiry"] --> P94["94 Quotation"]
    P94 --> P96["96 Purchase order"]
    P96 --> P97["97 Purchase order confirmation"]
    P97 --> P98["98 Delivery note<br/>(beta)"]
    P98 --> P99["99 Invoice<br/>(beta)"]
```

A bidder asks for the prices of the materials in a tender (93) and uses the quotation (94)
for their own bid. After winning the contract, they order the materials (96). An order can also
call off part of an earlier one.

The library does not support the [beta phases](../README.md#beta-phases) 98 and 99. For
version 3.1, gaeb.de has trade schemas only in edition 2007-11, not in 2009-12.

## Content

All trade phases have the same structure and differ only in meaning: a quantity, for
example, is asked for, offered or ordered.

| Term | Meaning |
|---|---|
| Transaction | Numbers, delivery date and kind, price validity, currency, discounts and surcharges on the whole transaction, cash discount, raw material prices (e.g. copper price) |
| Partner | Customer, supplier, delivery place, planner |
| Order item | Article (EAN, article numbers of supplier, customer, catalogue), quantity, unit, text, list and net price, price basis, discounts, delivery place, raw material shares |
| Reference to the BoQ | Ordinal numbers of the customer and of the supplier per article; the scheme of these numbers is set in the transaction, separately for both |

The inquiry, the quotation, the purchase order and its confirmation each have a number of
their own. The later phases can repeat the numbers of the earlier ones. The deadline for
answering an inquiry (93) and the price validity of a quotation (94) share one field.

Items can be normal, alternative or provisional items and can form a set (Jumbo-Position)
of a main item and sub-items. The quantities of the sub-items are those for one unit of
the main item, and the sub-items are only for information.

### Prices

Discounts and surcharges (price modifications) apply in the order in which they appear,
first those of the item and then those of the transaction. Each is a percentage, an amount
or a factor. One can depend on a raw material price, and one of the type `info` is only
for information.

GAEB does not define clearly what the net price of an item is for. The rules in the
[GAEB wiki](https://itek-wissen.atlassian.net/wiki/spaces/GW/pages/32866396) say one
unit of the quantity, an example there gives the price of the whole item, and some
programs divide by the price basis. The library therefore keeps all trade prices as they
are and calculates no totals.

### Errors in the schemas

| Version | Error |
|---|---|
| 3.1 | The names of the customer are misspelled, e.g. `CostumerInfo` and `CustumerArtNo` |
| 3.1 | A price modification cannot refer to a raw material price, because the schema declares the reference as a new identifier |
| 3.2 | The weight shares of a raw material price are misspelled as `WeigthPart` |

The library reads and writes these names and calls the fields the same in all versions.
