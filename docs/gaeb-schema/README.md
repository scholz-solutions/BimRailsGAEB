# GAEB DA XML

GAEB DA XML is the German standard for exchanging bills of quantities, orders, invoices and
similar data in construction. This documentation explains what the files are about: the
processes, the parties, the content they exchange and the patterns that recur. It does not
describe the structure of the XML.

The sources are the official schemas of version 3.4 (2026-09) and their
[technical documentation](https://www.gaeb.de/de/service/downloads/gaeb-datenaustausch/)
(Fachdokumentation, in German). For the context, they are the
[laws and rules](01-processes-and-phases.md#sources) that the documents serve. Older versions
can differ in details. Where this
documentation interprets the sources, it says so.

## The basic idea

A GAEB file is usually **one step in a business transaction**: a request for bids, a bid,
an order, an invoice, a measurement, a purchase order. It answers three questions:

1. **Which step is it?** The phase, e.g. 84 for a bid. It should also be in the file
   extension, here `.X84`.
2. **Who is involved?** Client, bidder, supplier and so on.
3. **Which work is it about?** Usually a bill of quantities (BoQ).

## Contents

The pages go from the overall context to the details:

1. [Processes and phases](01-processes-and-phases.md): why the documents exist, who writes
   which one for whom, and a page for each process that describes its documents
2. [Structure of a GAEB document](02-document-structure.md): the parts of a document and
   how they fit together
3. [Cross-cutting patterns](03-cross-cutting-patterns.md): parties, catalogues, change
   orders, alternatives, references, totals

## Beta phases

GAEB publishes some phases only as beta: the room book (61), which describes a building by
its rooms, the price comparison (84P), which combines a tender with the bids for it, and
the delivery note (98) and invoice (99) of the trade. The library does not support beta
phases on principle. Their schemas can still change, and files written by one edition might
be invalid in the next. A phase can be added once GAEB has released it.

## Glossary

The documentation uses the terms of the library:

| German | English | In the library |
|---|---|---|
| Alternativposition | alternative | `Alternative` |
| Angebotsabgabe | bid | `DocumentKind::Bid` |
| Angebotsaufforderung | request for bids, tender | `DocumentKind::Tender` |
| Artikelposition | order item | `OrderItem` |
| Auf- und Abgebotsverfahren | markup/markdown procedure | `MasterAgreement::bidding_up_down` |
| Aufmaß, Mengenermittlung | measurement, quantity determination | `QuantityDetermination` |
| Auftraggeber | client | `Document::client` |
| Auftragnehmer, Bieter | contractor, bidder | `Document::contractor` |
| Auftragserteilung | contract award, order | `DocumentKind::Order` |
| Ausführungsbeschreibung | performance description | `PerformanceDescription` |
| Ausführungsort | construction site | `Site` |
| Baukostenkatalog | cost catalogue | `DocumentKind::CostCatalogue` |
| Bedarfsposition | provisional item | `ItemFlags::provisional` |
| Bedarfsträger | requester | `Document::requesters` |
| Bestellung | purchase order | `DocumentKind::PurchaseOrder` |
| DEL-Notierung | raw material price | `RawMaterialPrice` |
| Einheitspreis (EP) | unit price | `Price` |
| Einzelauftrag | call order | `CallOrder`, `DocumentKind::CallOrder` |
| freie Menge | free quantity | `quantity_to_be_determined` |
| Handel-Preisangebot | quotation | `DocumentKind::Quotation` |
| Hinweistext | remark | `Remark` |
| Jumbo-Position | set | `OrderItemRole::Set`, `PartOfSet` |
| Kalkulationsdaten | calculation of the prices | `DocumentKind::Calculation` |
| Kostenansatz | cost approach | `CostApproach` |
| Kostenanschlag | cost estimate | `DocumentKind::CostEstimate` |
| Kostenart | cost type | `CostType` |
| Kostenermittlung | cost determination | `CostDetermination` |
| Leistungsbeschreibung | specification | `DocumentKind::Specification` |
| Leistungsverzeichnis (LV) | bill of quantities (BoQ) | `BillOfQuantities` |
| Los, Abschnitt (LV-Bereich) | lot, section (category) | `Category` |
| Nachlass | discount | `discount_percent`, `discount_amount` |
| Nachtrag | change order | `ChangeOrder` |
| Nebenangebot | alternative bid | `DocumentKind::AlternativeBid` |
| Ordnungszahl (OZ) | ordinal number | `number`, `full_number` |
| Pauschalposition | lump sum item | `ItemFlags::lump_sum` |
| Position, Teilleistung | item | `Item` |
| Preisanfrage | price inquiry | `DocumentKind::PriceInquiry` |
| Preisspiegel | price comparison | `PriceComparison` |
| Rahmenvertrag | master agreement | `MasterAgreement` |
| Rechnung | invoice | `Invoice`, `DocumentKind::Invoice` |
| Rechnungsanteil | invoice share | `InvoiceShare` |
| Skonto | cash discount | `CashDiscount` |
| Stundenlohnarbeiten | hourly paid work | `ItemFlags::hourly` |
| Textergänzung | text complement | `TextComplement` |
| Unterbeschreibung | sub-description | `SubDescription` |
| Vergabeeinheit | work package | `WorkPackage` |
| Vorhalteleistung | use of provided plant | `Usage` |
| Zeitvertrag | time contract | `DocumentKind::TimeContract` and others |
| Zuschlagsposition | markup item | `MarkupItem` |

The names are those of Rust. The [user guide](../guide.md#python-details) shows how they
look in Python, and [which phase is which kind of document](../guide.md#versions-and-kinds-of-documents).
