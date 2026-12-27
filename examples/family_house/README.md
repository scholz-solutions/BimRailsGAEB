# The house of Max Mustermann

Max renovates his family house. This example plays the whole project, from the first cost estimate
to the yearly service. GAEB is the German standard for exchanging construction documents as XML files,
and the example uses every kind of document that the library supports.

```bash
just example
```

This needs the [setup](../../CONTRIBUTING.md#setup) of the repository. The program prints the story and
writes the files to `output/`, after it has deleted the old ones. It is also an integration test: it
stops if a file is incomplete, if a total is wrong, or if a kind of document was not used.

To learn the library, start with [`windows_klar.py`](parties/windows_klar.py). Klar bids, measures
and sends an invoice, in about 50 lines. The library is `bimrails_gaeb`, imported as `gaeb`. It has the
documents and the `WorkPackage` that creates them, and the [guide](../../docs/guide.md) explains
both. The code in [`shared/`](shared) belongs to the example. You can copy it and adapt it.

## The project

The house is from 1974 and loses heat everywhere. Max wants an insulated roof, new windows, an
insulated facade, and ventilation with heat recovery. He can spend 125,000 € including VAT.

The trades depend on each other. With new windows and a new roof, less air gets through the gaps, so the
house needs a ventilation concept (DIN 1946-6). The windows come before the insulation, which overlaps their
frames. The holes for the ventilation also come first, and all trades share one scaffold.

People and prices are made up. The steps follow the
[service phases](../../docs/gaeb-schema/01-processes-and-phases.md) (Leistungsphasen, LPH) of the
HOAI, and the costs follow the
[cost groups](../../docs/gaeb-schema/processes/costs-and-calculation.md) of DIN 276.

| Party | Role | GAEB version |
| --- | --- | --- |
| [Max](parties/client_max.py) | client (Bauherr): decides, signs and pays | 3.4 |
| [Linden](parties/architect_linden.py) | architect: plans, compares the bids, checks the invoices | 3.4 |
| [Institute](parties/institute.py) | publishes usual costs and standard texts | 3.4 |
| [Holzer](parties/roof_holzer.py) | roof | 3.3 |
| [Nord](parties/tiles_nord.py) | sells the roof tiles to Holzer | 3.1 |
| [Spengler](parties/gutters_spengler.py) | gutters, as a subcontractor of Holzer | 3.3 |
| [Kessler](parties/roof_kessler.py) | roof, but gets no order | 3.2 |
| [Klar](parties/windows_klar.py) | windows | 3.3 |
| [Span](parties/windows_span.py) | windows, but gets no order | 3.1 |
| [Brise](parties/ventilation_brise.py) | ventilation, and its service later | 3.3 |
| [Kern](parties/drilling_kern.py) | drills the holes for the ventilation, in a consortium with Brise | 3.2 |
| [Putz](parties/facade_putz.py) | facade | 3.3 |

## Who has which documents

Each party has its own collection of documents. Two parties only exchange XML files, and both keep a
copy. A box is the collection of one party. The numbers are the kinds of documents that they
exchange, and [a table](#where-to-find-each-document) gives their names:

```mermaid
flowchart LR
    Institute["<b>Institute</b><br/>costs and standard items"] <-- "50, 80" --> Linden
    Linden["<b>Linden</b><br/>architect"] <-- "31, 51, 81, 82, 83Z, 89" --> Max["<b>Max</b><br/>client"]
    Holzer["<b>Holzer</b><br/>roof"] <-- "93, 94, 96, 97" --> Nord["<b>Nord</b><br/>supplier"]
    Holzer <-- "86, 31, 89B" --> Spengler["<b>Spengler</b><br/>subcontractor"]
    Brise["<b>Brise</b><br/>ventilation"] <-- "83, 52" --> Kern["<b>Kern</b><br/>partner in the consortium"]
    Max <-- "83, 84, 86, 87, 31, 89" --> Holzer
    Max <-- "83, 84, 86, 31, 89,<br/>83Z, 84Z, 86ZR, 86ZE" --> Brise
    Max <-- "83, 84, 86, 31, 89" --> Klar["<b>Klar</b><br/>windows"]
    Max <-- "83, 85, 86, 31, 89" --> Putz["<b>Putz</b><br/>facade"]
    Max <-- "83, 84" --> Kessler["<b>Kessler</b><br/>roof, no order"]
    Max <-- "83, 84" --> Span["<b>Span</b><br/>windows, no order"]
```

Max signs all contracts, so he exchanges the files with the companies, as
[GAEB](https://www.gaeb.de/wp-content/uploads/2026/12/Fachdokumentation_GAEB-DA-XML_3.4_2026-09.pdf)
describes it (chapter 3). Linden needs these files to compare bids and to check invoices. For this, Max
gives Linden copies, which is an agreement of the two and not a rule of GAEB.

No company sees the bids of the others. Max does not see what Holzer pays for tiles and gutters, or
how Brise and Kern calculate.

## How a step works

The file of a party starts with its steps and ends with what only this party knows, such as its
prices. Most steps work like this one of Klar:

```python
def bid() -> None:
    tender = WINDOWS.last("tender")
    draft, _ = WINDOWS.package().create_bid(tender)
    display.missing(draft)
    offer = complete_bid(draft, KLAR, PRICES, product="Klar Therm 3, Uw 0.85")
    WINDOWS.send(offer, MAX, "2027-06-14", "Bid windows Klar")
```

1. **Read.** `WINDOWS` is the folder `output/klar/windows`. Every step reads the XML files again, so
   Klar knows about the others only what is in these files.
2. **Create.** The library makes a draft of the bid from the tender. It also returns what it has left
   out, such as the deadline. The example does not need this list, so its name is `_`.
3. **Complete.** `display.missing` prints `draft.notices()`, which is what is still missing, for
   example `contractor: missing`. Klar enters its prices and its name.
4. **Send.** `offer.to_xml()` goes to a file in the folder of Klar, and to one in the folder of Max. If
   the program of a recipient is older, the recipient gets a converted file. Lines with `!` say
   what the older version cannot contain.

## The story

[`__main__.py`](__main__.py) lists all steps in their order. The docstring of a step says what
happens, and the program prints it. The diagrams show the files.

### 1. Planning and tenders (LPH 2 to 6)

Linden calculates the costs three times, each time with more detail. The third time, there is a bill of
quantities (Leistungsverzeichnis): the list of all items with their texts, quantities and
prices.

```mermaid
sequenceDiagram
    participant Institute
    participant Linden
    participant Max
    Institute->>Linden: 50 Usual costs
    Linden->>Max: 51 Rough estimate
    Linden->>Max: 51 Cost calculation
    Institute->>Linden: 80 Standard items
    Linden->>Max: 31 Planned quantities
    Linden->>Max: 81 Specification
    Linden->>Max: 82 Priced bill
```

### 2. Bids and award (LPH 7)

Each trade gets its part of the bill of quantities as a tender. The diagram shows the roof, without the
bid of Kessler:

```mermaid
sequenceDiagram
    participant Linden
    participant Max
    participant Holzer
    participant Nord
    Max->>Holzer: 83 Tender
    Holzer->>Nord: 93 Price inquiry
    Nord->>Holzer: 94 Quotation
    Holzer->>Max: 84 Bid
    Max-->>Linden: copies of all bids
    Note over Linden: compares the prices
    Max->>Holzer: 86 Order
    Holzer->>Max: 87 Confirmation
```

#### Two companies, one bid (52)

Brise and Kern bid together as a consortium (Bietergemeinschaft). Kern drills 0.8 holes per hour. An
hour costs 48.00 €, so the wages for one hole are 60.00 €, or 73.20 € with the markup of 22 %. With
material and machines, one hole costs 130.33 €. Brise uses the same cost types and markups for its
own items.

```mermaid
sequenceDiagram
    participant Max
    participant Brise
    participant Kern
    Max->>Brise: 83 Tender
    Brise->>Kern: 83 Copy of the tender
    Kern->>Brise: 52 Calculation of the drilling
    Note over Brise: calculates the other items
    Brise->>Max: 84 Bid of both, only prices
```

The [domain documentation](../../docs/gaeb-schema/processes/costs-and-calculation.md#calculation-52)
says when companies exchange a calculation.

### 3. Construction (LPH 8)

Only measured work is paid. The other trades measure once and send one invoice. The roof has more
files, because of a change order (Nachtrag), a subcontractor and two invoices:

```mermaid
sequenceDiagram
    participant Linden
    participant Max
    participant Holzer
    participant Nord
    participant Spengler
    Holzer->>Nord: 96 Purchase order
    Nord->>Holzer: 97 Confirmation
    Holzer->>Spengler: 86 Order for the gutters
    Linden->>Max: 81 Repair of the rafters
    Max->>Holzer: 83 Tender for the change
    Holzer->>Max: 84 Bid for the change
    Max->>Holzer: 86 Order for the change
    Holzer->>Max: 31 Measured quantities
    Holzer->>Max: 89 First invoice
    Spengler->>Holzer: 31 Measured gutters
    Spengler->>Holzer: 89B Invoice supplement
    Holzer->>Max: 31 Measured quantities
    Holzer->>Max: 89 Final invoice
    Max-->>Linden: copies of all files
    Note over Linden: checks the invoice
    Linden->>Max: 89 Checked invoice
    Max->>Holzer: 89 Checked invoice
    Linden->>Max: 51 Final costs
```

### 4. After the project

Max and Brise sign a time contract (Zeitvertrag) for the service of the ventilation. GAEB made it for
regular maintenance, for example by a town with many buildings. For one house, it only
shows the documents.

```mermaid
sequenceDiagram
    participant Institute
    participant Linden
    participant Max
    participant Brise
    Linden->>Institute: 50 Costs per unit
    Linden->>Max: 83Z Draft of the tender
    Max->>Brise: 83Z Tender
    Brise->>Max: 84Z Bid
    Max->>Brise: 86ZR Time contract
    Max->>Brise: 86ZE Call order
    Brise->>Max: 31 Measured quantities
    Brise->>Max: 89 Invoice
```

## Where to find each document

| Document | Step | Method of `WorkPackage` |
| --- | --- | --- |
| 31 Quantity determination | `architect_linden.plan_quantities`, `windows_klar.measure_work` | `create_quantity_determination` |
| 50 Cost catalogue | `architect_linden.share_costs` | `create_cost_catalogue` |
| 51 Cost determination (rough estimate, cost calculation, final costs) | `architect_linden.estimate_costs` | `create_cost_determination` |
| 52 Calculation | `drilling_kern.calculate` | `create_calculation` |
| 80 Catalogue | `institute.send_standard_items` | – |
| 81 Specification | `architect_linden.describe_work` | `create_specification` |
| 82 Cost estimate (the priced bill) | `architect_linden.enter_usual_prices` | `create_cost_estimate` |
| 83 Tender | `client_max.ask_for_bids` | `create_tender` |
| 84 Bid | `windows_klar.bid` | `create_bid` |
| 85 Alternative bid | `facade_putz.bid` | `create_alternative_bid` |
| 86 Order | `client_max.give_orders` | `create_order` |
| 87 Order confirmation | `roof_holzer.confirm_order` | `create_order_confirmation` |
| 83Z Tender for a time contract | `architect_linden.prepare_service` | `create_time_contract_tender` |
| 84Z Bid for a time contract | `ventilation_brise.bid_for_service` | `create_bid` |
| 86ZR Time contract | `client_max.agree_on_service` | `create_order` |
| 86ZE Call order | `client_max.call_service` | `create_call_order` |
| 89 Invoice | `windows_klar.send_invoice` | `create_invoice` |
| 89B Invoice supplement | `gutters_spengler.send_invoice_supplement` | `create_invoice_supplement` |
| 93 Price inquiry | `roof_holzer.ask_for_tiles` | – |
| 94 Quotation | `tiles_nord.quote` | `create_quotation` |
| 96 Purchase order | `roof_holzer.order_tiles` | `create_purchase_order` |
| 97 Purchase order confirmation | `tiles_nord.confirm` | `create_purchase_order_confirmation` |

The steps without a method build the document themselves, because there is no document to create it
from. `WorkPackage.compare_bids` compares the bids, in `architect_linden.compare_bids`.
