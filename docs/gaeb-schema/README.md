# GAEB DA XML – domain structure

This documentation explains what GAEB DA XML is about: its processes, the parties
involved, the content they exchange and the patterns that recur. It does not describe the
structure of the XML.

It covers the whole standard. The library supports only the
[bill of quantities](processes/bill-of-quantities.md) (80 to 87), the
[quantity determination](processes/quantity-determination.md) (31),
[costs and calculation](processes/costs-and-calculation.md) (50 to 52) and
[trade](processes/trade.md) (93, 94, 96 and 97).

The source is version 3.4 of the official schemas from gaeb.de (2026-09). For the
invitation to tender (83), versions 3.2 and 3.3 have the same domain structure. They only
lack some fields, have more mandatory fields and check the format of the IBAN less
strictly.

## The basic idea

GAEB is a language for **exchanging construction work information between parties**
along a process. A file is usually **one step in a business transaction**: an invitation
to tender, a bid, an order, an invoice, a measurement, a purchase order.

This gives three questions that a GAEB file answers:

1. **Which process step are we in?** (phase, e.g. "bid submission")
2. **Who is involved?** (client, bidder, supplier, …)
3. **Which work is it about?** (usually a bill of quantities)

## Contents

| Chapter | Content |
|---|---|
| [1. Structure of a GAEB document](01-document-structure.md) | The parts of a document and how they fit together |
| [2. Processes and phases](02-processes-and-phases.md) | Which business transactions exist and how they relate |
| [2.1 Quantity determination](processes/quantity-determination.md) | Measurement (31) |
| [2.2 Costs and calculation](processes/costs-and-calculation.md) | Construction cost catalogue (50.x), cost determination from cost estimate to final cost statement (51.x), calculation (52) |
| [2.3 Room book](processes/room-book.md) | Spatial breakdown of a building (61) |
| [2.4 Bill of quantities](processes/bill-of-quantities.md) | Tender and award (80–87), price comparison (84P); items, quantities, prices, texts |
| [2.5 Time contract](processes/time-contract.md) | Framework contract by bid procedure or by percentage mark-up/mark-down procedure (83Z–86ZE) |
| [2.6 Invoice](processes/invoice.md) | Billing (89, 89B) |
| [2.7 Trade](processes/trade.md) | Trade business and wholesaler (93–99) |
| [3. Cross-cutting domain patterns](03-cross-cutting-patterns.md) | Parties, classification, change orders, alternatives, references, totals |

## Beta phases

GAEB publishes some phases only as beta: the room book (61), the price comparison (84P),
and the delivery note (98) and invoice (99) of the trade. The library does not support
beta phases on principle. Their schemas can still change, and files written by one
edition might be invalid in the next. A phase can be added once GAEB has released it.

This documentation describes the beta phases too and marks them.

## Terms in the library

Some terms in this documentation differ from the names in the library:

| German | This documentation | Library |
|---|---|---|
| Angebotsaufforderung | invitation to tender | `Phase::RequestForBids` |
| Kostenanschlag | pre-tender estimate | `Phase::CostEstimate` |
| Zuschlagsposition | surcharge item | `MarkupItem` |
| Bedarfsposition | contingency item | `ItemFlags::provisional` |
| Hinweistext | note text | `Remark` |
| Ausführungsbeschreibung | execution description | `PerformanceDescription` |
| Rahmenvertrag | framework contract | `MasterAgreement` |
| Einzelauftrag | call-off order | `IndividualOrder` |
| Bedarfsträger | requiring body | `Document::requesters` |
| Handel-Preisanfrage | price inquiry | `Phase::PriceInquiry` |
| Handel-Preisangebot | quotation | `Phase::PriceQuotation` |
| Handel-Bestellung | purchase order | `Phase::PurchaseOrder` |
| Handel-Auftragsbestätigung | order confirmation (trade) | `Phase::PurchaseOrderConfirmation` |
| Artikelposition | article item | `OrderItem` |
| Jumbo-Position | bill-of-materials structure | `OrderItemRole::Set`, `PartOfSet` |
| DEL-Notierung | raw material quotation | `RawMaterialPrice` |
| Vorhalteleistung | provision of equipment | `Usage` |
| Kostenansatz | cost rate | `CostApproach` |
| freie Menge | free quantity | `quantity_to_be_determined` |

## Domain patterns at a glance

1. **One transaction, many steps.** A business transaction (e.g. an award) consists of
   one or more phases. All phases of a transaction talk about the same subject. Each
   phase contains only the part it needs.
2. **The work is structured hierarchically.** Bill of quantities → sections (e.g. lots,
   divisions, titles; no lots in the time contract) → items. The ordinal number is the
   domain address of each item; measurement and trade articles refer to BoQ items
   through it.
3. **An item is work × quantity × price.** On top come properties that determine how
   the item counts in the contract (contingency, alternative, lump sum, …).
4. **Whoever knows something supplies it.** The client describes the work, the bidder
   supplies the prices, the contractor the billed quantities. The phases mirror these
   responsibilities.
5. **Settings apply to the whole.** Ordinal number scheme, unit price components,
   catalogues and time unit are set once for the bill of quantities, the currency for
   the project or award, and in cost determination and trade for the transaction. They
   then apply to all items.
6. **Everything can be classified.** Almost every subject can be assigned to catalogues
   (cost groups, trades, sustainability). This allows evaluations across the work
   breakdown.
7. **Changes and variants are part of the model.** Change orders with status, base and
   alternative items, alternative bids and contingency items are built in and not a
   special case.

---

[1. Structure of a GAEB document](01-document-structure.md) →
