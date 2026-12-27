# The house of Max Mustermann

The renovation of a family house from the first cost estimate to the yearly service, told by the
files that the parties send each other. It uses every kind of document that the library supports.

```bash
just example
```

Each party has its own code in [`parties/`](parties). A party only knows the files in its own
folder: it reads them, does its work, and sends new files to others. The program
[`__main__.py`](__main__.py) only says whose turn it is.

The program prints the story and writes the files to `output/`. You can open them in any other GAEB
program. It is also an integration test: it stops if a file is incomplete, if an amount is
wrong, or if a kind of document was not used.

The people, the house and the prices are made up. The steps are real: they follow the service
phases (Leistungsphasen, LPH) of the HOAI and the cost groups of DIN 276. The
[domain documentation](../../docs/gaeb-schema/01-processes-and-phases.md) explains them.

## The project

Max Mustermann owns a family house from 1974. It loses heat everywhere, so he wants a new
insulated roof, new windows, an insulated facade, and ventilation with heat recovery. He has
125,000 € including VAT.

All four belong together:

- New windows and a new roof make the house airtight. Moist air no longer gets out by itself, so a
  ventilation concept (DIN 1946-6) is needed. Fans with heat recovery then keep the heat inside.
- The insulated wall is thicker. The roof has to reach further out, the windows sit flush with
  the insulation, and the holes for the ventilation come before the insulation.
- Roof, windows and facade share one scaffold.

The design meets the U-values that the BEG asks for a grant: 0.14 W/(m²K) for the roof, 0.20 for the
wall and 0.95 for the windows.

| Who | Role | Version | Code |
| --- | --- | --- | --- |
| Max Mustermann | client (Bauherr), decides, signs and pays | 3.4 | [`client_max.py`](parties/client_max.py) |
| Linden Architects | plans, describes the work, compares the bids and checks the invoices, all for Max | 3.4 | [`architect_linden.py`](parties/architect_linden.py) |
| Holzer Carpentry | bids for the roof, and wins | 3.3 | [`roof_holzer.py`](parties/roof_holzer.py) |
| Spengler Sheet Metal | installs the gutters for Holzer | 3.3 | [`gutters_spengler.py`](parties/gutters_spengler.py) |
| Kessler Roofing | also bids for the roof | 3.2 | [`roof_kessler.py`](parties/roof_kessler.py) |
| Klar Windows | bids for the windows, and wins | 3.3 | [`windows_klar.py`](parties/windows_klar.py) |
| Span Joinery | also bids for the windows, with an old program | 3.1 | [`windows_span.py`](parties/windows_span.py) |
| Brise Ventilation | installs the ventilation, and later looks after it | 3.3 | [`ventilation_brise.py`](parties/ventilation_brise.py) |
| Kern Core Drilling | drills the holes for the ventilation, in a consortium with Brise | 3.2 | [`drilling_kern.py`](parties/drilling_kern.py) |
| Putz Facades | insulates the facade, with an idea of its own | 3.3 | [`facade_putz.py`](parties/facade_putz.py) |
| Nord Building Supplies | sells the roof tiles to Holzer | 3.1 | [`tiles_nord.py`](parties/tiles_nord.py) |
| Institute for Building Costs | publishes usual costs and standard texts | 3.4 | [`institute.py`](parties/institute.py) |

## Who has which documents

There is no common folder. Each party has its own collection of documents, and a file is only in
the collections of the two parties that exchange it. In the diagram, each box is such a
collection, and the numbers are the kinds of documents that go along the line:

```mermaid
flowchart LR
    Institute["<b>Institute</b><br/>costs and standard items"] <-- "50, 80" --> Linden
    subgraph client["Project of Max"]
        Linden["<b>Linden</b><br/>architect"] <-- "31, 51, 81, 82, 83Z, 89" --> Max["<b>Max</b><br/>client"]
    end
    subgraph roof["Holzer's own project"]
        Holzer["<b>Holzer</b><br/>roof"] <-- "93, 94, 96, 97" --> Nord["<b>Nord</b><br/>supplier"]
        Holzer <-- "86, 31, 89B" --> Spengler["<b>Spengler</b><br/>subcontractor"]
    end
    subgraph ventilation["Brise's own project"]
        Brise["<b>Brise</b><br/>ventilation"] <-- "83, 52" --> Kern["<b>Kern</b><br/>partner in the consortium"]
    end
    Max <-- "83, 84, 86, 87, 31, 89" --> Holzer
    Max <-- "83, 84, 86, 31, 89,<br/>83Z, 84Z, 86ZR, 86ZE" --> Brise
    Max <-- "83, 84, 86, 31, 89" --> Klar["<b>Klar</b><br/>windows"]
    Max <-- "83, 85, 86, 31, 89" --> Putz["<b>Putz</b><br/>facade"]
    Max <-- "83, 84" --> Losers["<b>Kessler</b> and <b>Span</b><br/>no order"]
```

- **Max and Linden** are two parties. As in the
  [documentation of GAEB](https://www.gaeb.de/wp-content/uploads/2026/12/Fachdokumentation_GAEB-DA-XML_3.4_2026-09.pdf)
  (chapter 3), the architect exchanges the planning with the client, and only the client
  exchanges tenders, bids, orders and invoices with the companies. They are his contracts, and the
  architect [only assists him](https://www.bauprofessor.de/architektenvollmacht/). To do so, the
  architect gets a copy of each of these files, and gives back the checked invoice. GAEB does not
  describe this. In the example, it is an agreement between the two.
- **The companies** know only their own trade. None of them sees the bids of the others.
- **Holzer and Brise** each have a project of their own behind their bid. A file inside it never
  gets to Max: what the tiles cost, what the subcontractor charges, and how the partner
  calculates.

In the code, each party has an `Office` with a folder, such as `output/brise/`. In it, there is a
folder for each work, such as `ventilation/`. The code of a party starts with its steps, and ends with
what only this party knows, such as its prices. A step always works like this one of Holzer:

```python
def confirm_order() -> None:
    """Holzer confirms the order."""
    order = OFFICE.last("roof", "order")
    confirmation, _ = OFFICE.package("roof").create_order_confirmation(order)
    OFFICE.send(confirmation, MAX, "roof", "2027-07-05", "Confirmation roof")
```

1. **Read:** the office reads the XML files in the folder of Holzer. `package` puts all of them into
   a `WorkPackage`, and `last` returns the newest document of a kind.
2. **Work:** the library creates the next document, and Holzer completes it.
3. **Send:** the office writes one file to the own folder, and one to the folder of the recipient, in a
   version that its program can read.

Nothing stays in memory between two steps, and no party imports the code of another one. So all that
a party knows about the others comes from their files, as in reality. Only the address book is
common. The numbers of the files go through the whole story, so a gap in a folder is a file that
this party does not know.

## The story, step by step

Every step creates a new file from the one before. The tables say what the new file takes over,
what is added, and who does it. `roof_holzer.bid` is the function `bid` in `parties/roof_holzer.py`,
and the program prints the same name. The last column names the methods of `WorkPackage` that it
uses. The diagrams show who sends each file to whom.

### 1. Planning (LPH 2 and 3)

Max wants to know if his money is enough.

```mermaid
sequenceDiagram
    participant Institute
    box rgba(70, 130, 180, 0.2) Project of Max
        participant Linden
        participant Max
    end
    Institute->>Linden: 50 Cost catalogue
    Linden->>Max: 51 Rough estimate
    Linden->>Max: 51 Cost calculation
```

| Files | What happens | Step | Method |
| --- | --- | --- | --- |
| → 50 | The institute sells a catalogue with the usual costs of a roof, an insulated wall and a ventilation. | [`institute.send_usual_costs`](parties/institute.py) | – |
| 50 → 51 | The architect takes the usual costs of a roof or an insulated wall from a cost catalogue and adds the size of the house. The result is a rough estimate. Max compares it with his budget. | [`architect_linden.estimate_costs`](parties/architect_linden.py) | `create_cost_determination` |
| 51 → 51 | The final design is ready. The architect calculates the costs again, now by the third level of DIN 276 and with the area of the roof as a formula. | [`architect_linden.calculate_costs`](parties/architect_linden.py) | – |

### 2. Preparing the tenders (LPH 5 and 6)

The architect draws every detail (Ausführungsplanung, LPH 5) and then describes the work.

```mermaid
sequenceDiagram
    participant Institute
    box rgba(70, 130, 180, 0.2) Project of Max
        participant Linden
        participant Max
    end
    Institute->>Linden: 80 Item library
    Linden->>Max: 31 Planned quantities
    Linden->>Max: 81 Specification
    Linden->>Max: 82 Priced bill
```

| Files | What happens | Step | Method |
| --- | --- | --- | --- |
| → 80 | The institute also has a library of standard texts. | [`institute.send_standard_items`](parties/institute.py) | – |
| 80 → 31 | The architect chooses the items that the house needs from a library of standard texts. Some things are still open: the gutters can be of zinc or copper (alternative), and nobody knows how much old plaster is loose (provisional item). For each item, the architect writes down how its quantity follows from the drawings, such as `2*9.8*6.3` for the two sides of the roof (Mengenermittlung). | [`architect_linden.plan_quantities`](parties/architect_linden.py) | `create_specification`, `create_quantity_determination` |
| 80, 31 → 81 | The specification has the text of each item, and the planned quantities, rounded up. Max reads it. | [`architect_linden.describe_work`](parties/architect_linden.py) | `create_specification` |
| 81 → 82 | The architect enters the usual price of every item. This is the most exact estimate before there are bids, and it is compared with the cost calculation. | [`architect_linden.enter_usual_prices`](parties/architect_linden.py) | `create_cost_estimate` |

### 3. Bids and award (LPH 7)

Each trade gets its part of the bill as a tender: roof, windows, ventilation and facade. Max sends
the tenders and gets the bids, and Linden compares them.

The roof, without the losing bid:

```mermaid
sequenceDiagram
    box rgba(70, 130, 180, 0.2) Project of Max
        participant Linden
        participant Max
    end
    box rgba(205, 133, 63, 0.2) Holzer's own project
        participant Holzer
        participant Nord
    end
    Max->>Holzer: 83 Tender
    Holzer->>Nord: 93 Price inquiry
    Nord->>Holzer: 94 Quotation
    Holzer->>Max: 84 Bid
    Max-->>Linden: copies of all bids
    Note over Linden: compares the prices
    Max->>Holzer: 86 Order
    Holzer->>Max: 87 Confirmation
```

The ventilation, with the two partners:

```mermaid
sequenceDiagram
    box rgba(70, 130, 180, 0.2) Project of Max
        participant Linden
        participant Max
    end
    box rgba(205, 133, 63, 0.2) Brise's own project
        participant Brise
        participant Kern
    end
    Max->>Brise: 83 Tender
    Brise->>Kern: 83 Tender for the partner
    Kern->>Brise: 52 Calculation of the drilling
    Note over Brise: adds its own calculation
    Brise->>Max: 84 Bid of both, only prices
    Max-->>Linden: copy of the bid
    Max->>Brise: 86 Order
```

| Files | What happens | Step | Method |
| --- | --- | --- | --- |
| 82 → 83 | Max takes the part of a trade from the priced bill. The prices are left out, because the bidders must not see them, and a deadline is added. Kessler can only read version 3.2, so this file is converted. | [`client_max.ask_for_bids`](parties/client_max.py) | `create_tender` |
| 83 → 93 | Holzer needs the price of the roof tiles. The square metres of the tender become a number of tiles, and Holzer asks the supplier. | [`roof_holzer.ask_for_tiles`](parties/roof_holzer.py) | – |
| 93 → 94 | The supplier adds its prices. | [`tiles_nord.quote`](parties/tiles_nord.py) | `create_quotation` |
| 94 → 84 | Holzer adds a markup and its own work to the price of the tiles. That is one unit price in the bid. Holzer also offers a cash discount (Skonto) of 3 % for payment within 14 days. | [`roof_holzer.bid`](parties/roof_holzer.py) | `create_bid` |
| 83 → 52 | Kern calculates the core drilling for the ventilation and gives the costs to its partner Brise. See [below](#two-companies-one-bid-52). | [`ventilation_brise.ask_partner`](parties/ventilation_brise.py), [`drilling_kern.calculate`](parties/drilling_kern.py) | `create_calculation` |
| 52 → 84 | Brise adds its own calculation. The bid contains only the unit prices, not the costs behind them. | [`ventilation_brise.bid`](parties/ventilation_brise.py) | `create_bid` |
| 83 → 84 | The other companies enter their prices. Klar and Span also name the window that they offer. | [`roof_kessler.bid`](parties/roof_kessler.py), [`windows_klar.bid`](parties/windows_klar.py), [`windows_span.bid`](parties/windows_span.py) | `create_bid` |
| 83 → 85 | Putz offers other boards for the facade that insulate as well and cost less. The changed item gets a new text. That is an alternative bid. | [`facade_putz.bid`](parties/facade_putz.py) | `create_alternative_bid` |
| 84, 85 → 86 | The architect compares all prices item by item (Preisspiegel). Span's old program has multiplied wrong, which shows when the file is read. Then Max decides, for example for gutters of copper. The order joins the texts of the tender with the prices of the bid. | [`client_max.give_copies`](parties/client_max.py), [`architect_linden.compare_bids`](parties/architect_linden.py), [`client_max.give_orders`](parties/client_max.py) | `compare_bids`, `create_order` |
| 86 → 87 | Holzer confirms the order. Then the architect compares the agreed prices with the estimates. | [`roof_holzer.confirm_order`](parties/roof_holzer.py), [`architect_linden.compare_contracts`](parties/architect_linden.py) | `create_order_confirmation` |

#### Two companies, one bid (52)

Brise installs ventilation units but cannot drill holes through a wall. Kern can. So they bid
together as a consortium (Bietergemeinschaft), and Brise leads it. Both have their own program for
calculations, and that is what the calculation (52) is for:

1. Brise gives the tender to Kern. Both need the same bill, because costs can only be added to
   items that the other side also has.

2. Kern calculates the drilling and sends a file with only this item. An item has one cost approach
   (Kostenansatz) for each cost type:

   | Cost type | Quantity × costs per unit ÷ output | Costs | Markup | In the price |
   | --- | --- | --- | --- | --- |
   | Wages | 1 h × 48.00 € ÷ 0.8 holes | 60.00 € | 22 % | 73.20 € |
   | Material | 1 × 24.00 € | 24.00 € | 12 % | 26.88 € |
   | Plant | 1 h × 22.00 € ÷ 0.8 holes | 27.50 € | 10 % | 30.25 € |
   | **One hole** | | | | **130.33 €** |

3. Brise reads the costs from this file, and also the cost types and markups, because both have to
   use the same. And nothing may be counted twice: Kern's material includes the sleeve in the
   wall, so Brise leaves it out.

4. Brise calculates the other items in the same way and sends one bid (84) for both. Both
   calculations stay with the partners. Max sees only 130.33 € for a hole.

If Kern were a subcontractor (Nachunternehmer) of Brise, it would often send only a bid (84) with
its price. Brise would then add a markup to that price. The calculation is for partners who
show each other their costs.

### 4. Construction (LPH 8)

The windows come first, then the holes for the ventilation, then the insulation around both.

The roof has the most files. The other trades only measure once and send one invoice.

```mermaid
sequenceDiagram
    box rgba(70, 130, 180, 0.2) Project of Max
        participant Linden
        participant Max
    end
    box rgba(205, 133, 63, 0.2) Holzer's own project
        participant Holzer
        participant Nord
        participant Spengler
    end
    Holzer->>Nord: 96 Purchase order
    Nord->>Holzer: 97 Its confirmation
    Linden->>Max: 81 Repair of the rafters
    Max->>Holzer: 83 Tender for the change
    Holzer->>Max: 84 Bid for the change
    Max->>Holzer: 86 Order for the change
    Holzer->>Max: 31 Measured quantities
    Holzer->>Max: 89 First invoice
    Holzer->>Spengler: 86 Order for the gutters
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

| Files | What happens | Step | Method |
| --- | --- | --- | --- |
| 94 → 96 → 97 | Holzer orders the tiles from the quotation, some more for breakage, and the supplier confirms. | [`roof_holzer.order_tiles`](parties/roof_holzer.py), [`tiles_nord.confirm`](parties/tiles_nord.py) | `create_purchase_order`, `create_purchase_order_confirmation` |
| 80 → 81 → 83 → 84 → 86 | Below the old tiles, the ends of six rafters are rotten. This change order (Nachtrag) repeats the steps of the award for one new item: the architect describes the repair, Max asks for a price, Holzer offers one, Max agrees. | [`architect_linden.describe_change`](parties/architect_linden.py), [`client_max.ask_for_change`](parties/client_max.py), [`roof_holzer.bid_for_change`](parties/roof_holzer.py), [`client_max.order_change`](parties/client_max.py) | `create_specification`, `create_tender`, `create_bid`, `create_order` |
| 86 → 31 | Each company measures what it has done, together with the architect (Aufmaß). It is the same kind of file as in the planning, but with the measures of the finished work. | [`roof_holzer.measure_first_month`](parties/roof_holzer.py), [`windows_klar.measure_work`](parties/windows_klar.py), [`ventilation_brise.measure_work`](parties/ventilation_brise.py), [`facade_putz.measure_work`](parties/facade_putz.py), [`roof_holzer.measure_rest`](parties/roof_holzer.py) | `create_quantity_determination` |
| 86, 31 → 89 | Only measured work is paid. The invoice takes the quantities from the measurements, and the prices from the order and the change order. From the first invoice of Holzer, Max keeps 5 % as security, as agreed in the contract. The last one contains all work, less the first invoice, which is deducted [without regard to the cash discount](https://www.bauprofessor.de/schlussrechnung/). Max and Holzer have agreed on the cash discount only once, in the first order. It applies to every invoice, and also to the change order. | [`roof_holzer.bill_first_month`](parties/roof_holzer.py), [`windows_klar.bill_work`](parties/windows_klar.py), [`ventilation_brise.bill_work`](parties/ventilation_brise.py), [`facade_putz.bill_work`](parties/facade_putz.py), [`roof_holzer.bill_all`](parties/roof_holzer.py) | `create_invoice` |
| 89 → 89 | The architect checks the last invoice of Holzer and cuts two hours without a signed time sheet. Max gets the checked invoice and sends it to Holzer. | [`architect_linden.check_invoice`](parties/architect_linden.py), [`client_max.return_checked_invoice`](parties/client_max.py) | – |
| 86 → 86 → 31 | Holzer passes the gutters on to Spengler, who installs and measures them. | [`roof_holzer.order_gutters`](parties/roof_holzer.py), [`gutters_spengler.measure_work`](parties/gutters_spengler.py) | `create_quantity_determination` |
| 86, 31 → 89B | Spengler bills the gutters to Holzer. An e-invoice between companies has no place for the bill of quantities, so a supplement goes with it. Max is a private person and does not need an e-invoice. | [`gutters_spengler.bill_work`](parties/gutters_spengler.py) | `create_invoice_supplement` |
| 89 → 51 | The architect adds up the invoices by the cost groups. This is what the renovation has really cost. | [`architect_linden.determine_final_costs`](parties/architect_linden.py) | – |

### 5. Operation (LPH 9)

The ventilation needs new filters and a cleaning every year. Max gives Brise a contract for four
years. Such time contracts are common for towns and housing companies. A private owner would
rarely write one, but the documents are the same.

```mermaid
sequenceDiagram
    participant Institute
    box rgba(70, 130, 180, 0.2) Project of Max
        participant Linden
        participant Max
    end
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

| Files | What happens | Step | Method |
| --- | --- | --- | --- |
| 51 → 50 | The architect divides the final costs by the size of the house, as a cost catalogue for the next project. | [`architect_linden.share_costs`](parties/architect_linden.py) | `create_cost_catalogue` |
| 80 → 83Z | The architect chooses the items for the service. This time the prices are already in the tender. Max sends it. | [`architect_linden.prepare_service`](parties/architect_linden.py), [`client_max.ask_for_service`](parties/client_max.py) | `create_time_contract_tender` |
| 83Z → 84Z | Brise only says how many percent more or less it wants, and names its hourly rate. | [`ventilation_brise.bid_for_service`](parties/ventilation_brise.py) | `create_bid` |
| 84Z → 86ZR | Max accepts. The prices are fixed for four years, but nothing is ordered yet. | [`architect_linden.compare_service`](parties/architect_linden.py), [`client_max.agree_on_service`](parties/client_max.py) | `compare_bids`, `create_order` |
| 86ZR → 86ZE | In October, Max orders the first service. The call order only says what is needed and how much of it. | [`client_max.call_service`](parties/client_max.py) | `create_call_order` |
| 86ZE → 31 → 89 | Brise measures and sends an invoice. The prices come from the time contract. | [`ventilation_brise.measure_service`](parties/ventilation_brise.py), [`ventilation_brise.bill_service`](parties/ventilation_brise.py) | `create_quantity_determination`, `create_invoice` |

## The costs at each stage

The program compares the costs at every stage, without cash discounts. DIN 276 has a name for each
stage:

| Stage | DIN 276 | LPH | Comes from |
| --- | --- | --- | --- |
| Rough estimate | Kostenschätzung | 2 | the size of the house and usual costs |
| Cost calculation | Kostenberechnung | 3 | the final design |
| Priced bill | Kostenvoranschlag | 6 | the quantities from the drawings of LPH 5, and usual prices |
| Contracts | Kostenanschlag | 7 | the bids that Max has accepted |
| Final costs | Kostenfeststellung | 8 | the checked invoices |

## The files

| File | What it is for |
| --- | --- |
| `__main__.py` | the story: which party does which step, in five chapters |
| `check.py` | the integration test after the last step |
| `parties/` | the code of each party: its steps, and what only this party knows |
| `shared/office.py` | how a party reads its files, and how it sends files to others |
| `shared/contacts.py` | the address book |
| `shared/bills.py`, `shared/texts.py` | choosing items, and entering quantities, prices and texts |
| `shared/calculating.py` | the calculation of prices from the costs |
| `shared/measuring.py` | quantities by REB 23.003, and invoices for the measured work |
| `shared/costs.py` | the cost groups and stages of DIN 276, and documents with costs |
| `shared/display.py` | everything that is printed |
