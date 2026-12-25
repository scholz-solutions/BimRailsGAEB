# GAEB DA XML

This documentation explains what GAEB DA XML files are about: the processes, the parties,
the content they exchange and the patterns that recur. It does not describe the structure
of the XML.

It covers the whole standard. The library supports only the
[bill of quantities](processes/bill-of-quantities.md) (80 to 87), the
[quantity determination](processes/quantity-determination.md) (31),
[costs and calculation](processes/costs-and-calculation.md) (50 to 52), the
[time contract](processes/time-contract.md) (83Z, 84Z, 86ZR and 86ZE), the
[invoice](processes/invoice.md) (89 and 89B) and [trade](processes/trade.md) (93, 94, 96
and 97).

The source is version 3.4 of the official schemas from gaeb.de (2026-09). They only define
the content of each phase. Who sends a file to whom, and in which order the phases follow
each other, is inferred. Older versions can differ in details.

## The basic idea

A GAEB file is usually **one step in a business transaction**: a request for bids, a bid,
an order, an invoice, a measurement, a purchase order. It answers three questions:

1. **Which step is it?** The phase, e.g. 84 for a bid.
2. **Who is involved?** Client, bidder, supplier and so on.
3. **Which work is it about?** Usually a bill of quantities (BoQ).

## Contents

1. [Structure of a GAEB document](01-document-structure.md): the parts of a document and
   how they fit together
2. [Processes and phases](02-processes-and-phases.md): all phases, with a chapter for each
   process
3. [Cross-cutting patterns](03-cross-cutting-patterns.md): parties, catalogues, change
   orders, alternatives, references, totals

## Beta phases

GAEB publishes some phases only as beta: the room book (61), the price comparison (84P),
and the delivery note (98) and invoice (99) of the trade. The library does not support
beta phases on principle. Their schemas can still change, and files written by one
edition might be invalid in the next. A phase can be added once GAEB has released it.

This documentation describes the beta phases too and marks them.

## Glossary

The documentation uses the terms of the library:

| German | English | In the library |
|---|---|---|
| Angebotsaufforderung | request for bids, tender | `Phase::RequestForBids` |
| Artikelposition | order item | `OrderItem` |
| Ausführungsbeschreibung | performance description | `PerformanceDescription` |
| Ausführungsort | construction site | `Site` |
| Bedarfsposition | provisional item | `ItemFlags::provisional` |
| Bedarfsträger | requester | `Document::requesters` |
| DEL-Notierung | raw material price | `RawMaterialPrice` |
| Einzelauftrag | individual order | `IndividualOrder` |
| freie Menge | free quantity | `quantity_to_be_determined` |
| Handel-Preisangebot | quotation | `Phase::PriceQuotation` |
| Hinweistext | remark | `Remark` |
| Jumbo-Position | set | `OrderItemRole::Set`, `PartOfSet` |
| Kostenansatz | cost approach | `CostApproach` |
| Kostenanschlag | cost estimate | `Phase::CostEstimate` |
| Los, Abschnitt (LV-Bereich) | category | `Category` |
| Rahmenvertrag | master agreement | `MasterAgreement` |
| Rechnungsanteil | invoice share | `InvoiceShare` |
| Vorhalteleistung | use of provided plant | `Usage` |
| Zuschlagsposition | markup item | `MarkupItem` |

---

[1. Structure of a GAEB document](01-document-structure.md) →
